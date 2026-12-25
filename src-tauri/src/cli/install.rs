//! `laufzeit game install`: runs a game's installer in a prefix and adds the
//! game it installed, in one step, so an agent can set a game up from a
//! setup file or a disc image the way the window's **Run setup file** does.
//! A disc image is mounted with udisks for the install and unmounted after.
//! The installer's window shows on the desktop as usual: one that can't be
//! told to run silently waits for someone (or a computer-use tool) to click
//! it through.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use clap::Args;
use futures_util::future::Either;
use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use super::store::{runner_or_default, stop_signal};
use super::{
    apply_settings, check_exe, config, ensure_prefix, name_from_exe, short_id, GameSettings, Out,
};
use crate::commands::disc_image::{disc_installer, is_disc_image, Disc};
use crate::commands::games::{add_game, prefix_wineserver, run_in_prefix};
use crate::commands::runners::scan_runners;
use crate::commands::shell_link::{find_recently_created_shortcuts, DetectedShortcut};
use crate::config::{load_config, lock_config, ConfigState};
use crate::error::AppError;
use crate::lock::LockExt;
use crate::models::{Game, GameInput};

#[derive(Args, Debug)]
pub(super) struct InstallGame {
    /// The installer: a setup .exe or .msi, or a disc image (.iso) whose
    /// installer is run
    installer: PathBuf,
    /// The prefix to install into; one Laufzeit doesn't know yet is added (and created)
    #[arg(long)]
    prefix: PathBuf,
    /// The runner's id; the newest Proton otherwise
    #[arg(long)]
    runner: Option<String>,
    /// The name in the library; the name of the installer's shortcut otherwise
    #[arg(long)]
    name: Option<String>,
    /// The game's exe, for an installer that creates no shortcut or several
    #[arg(long)]
    exe: Option<PathBuf>,
    /// On a disc image: the installer's path inside it, if it isn't the one
    /// autorun.inf names or setup.exe
    #[arg(long)]
    setup: Option<PathBuf>,
    #[command(flatten)]
    settings: GameSettings,
    /// Arguments for the installer, after `--`: e.g. `-- /VERYSILENT
    /// /SUPPRESSMSGBOXES` for an Inno Setup installer (GOG's), `-- /S` for NSIS
    #[arg(last = true, allow_hyphen_values = true)]
    installer_args: Vec<String>,
}

#[derive(Serialize)]
struct InstallResult {
    game: Game,
    installer_exit_code: Option<i32>,
    log_path: PathBuf,
}

pub(super) async fn install(app: &AppHandle, out: Out, args: InstallGame) -> Result<(), AppError> {
    let (runner_id, runner_choice) =
        runner_or_default(&scan_runners(&config(app).runners_dir)?, args.runner)?;
    let installer = check_exe(&args.installer)?;
    let prefix = under_config_lock(app, || ensure_prefix(app, out, &args.prefix))?;

    let disc = if is_disc_image(&installer) {
        let disc = Disc::mount(&installer)?;
        out.note(&format!(
            "Mounted {} at {}",
            installer.display(),
            disc.mount_point.display()
        ));
        Some(disc)
    } else {
        None
    };
    let program = match &disc {
        Some(disc) => disc_installer(&disc.mount_point, args.setup.as_deref())
            .map_err(|e| format!("{e}\nName the installer's path on the disc with --setup."))?,
        None => installer,
    };

    out.note(&format!(
        "Running {} with {runner_id}; if it opens a window, it waits until that is clicked through…",
        program.display()
    ));
    let started = SystemTime::now();
    let state: State<ConfigState> = app.state();
    let install = Box::pin(async {
        let ran = run_in_prefix(
            app,
            &state,
            &prefix.display().to_string(),
            &runner_id,
            &program.display().to_string(),
            &args.installer_args,
        )
        .await?;
        // A setup.exe often only starts the real installer and exits: the
        // prefix's wineserver runs until everything in it has ended.
        prefix_wineserver(app, &runner_id, &ran.prefix, "-w").await;
        Ok::<_, AppError>(ran)
    });
    let ran = match futures_util::future::select(install, Box::pin(stop_signal())).await {
        Either::Left((ran, _)) => ran?,
        Either::Right(_) => {
            // Ended here rather than by the signal, so that what still runs
            // in the prefix lets go of a disc image, which is unmounted as
            // `disc` goes.
            prefix_wineserver(app, &runner_id, &prefix, "-k").await;
            return Err("Stopped: the installer was ended".to_string().into());
        }
    };
    drop(disc);

    let shortcuts = find_recently_created_shortcuts(&ran.prefix, started);
    let explain = || {
        format!(
            "The installer exited with {}. Its log: {}",
            ran.status,
            ran.log_path.display()
        )
    };
    let picked = match &args.exe {
        Some(exe) => {
            let exe = check_exe(exe)?;
            let name = shortcuts
                .iter()
                .find(|s| Path::new(&s.exe_path) == exe.as_path())
                .map(|s| s.name.clone());
            (exe, name)
        }
        None => pick_shortcut(&shortcuts, &ran.prefix, &runner_id)
            .map_err(|message| format!("{message}\n{}", explain()))?,
    };
    let (exe, shortcut_name) = picked;

    let mut input = GameInput {
        name: args
            .name
            .or(shortcut_name)
            .unwrap_or_else(|| name_from_exe(&exe)),
        exe_path: exe,
        prefix_path: prefix,
        runner_id,
        runner_choice,
        env_vars: Default::default(),
        launch_args: String::new(),
        commands: Default::default(),
        notes: String::new(),
        umu_id: None,
        umu_store: None,
        overrides: Default::default(),
    };
    apply_settings(args.settings, &mut input);
    let game = under_config_lock(app, || add_game(app.clone(), input))?;
    let result = InstallResult {
        game,
        installer_exit_code: ran.status.code(),
        log_path: ran.log_path,
    };
    out.print(&result, || {
        format!(
            "Installed and added \"{}\" ({}): {}",
            result.game.name,
            short_id(&result.game),
            result.game.exe_path.display()
        )
    })
}

/// Runs `change` on the config as it is on disk, holding the config lock.
/// `game install` doesn't hold it from its start (see `changes_config`):
/// an installer can run for an hour, and the window would wait for the lock
/// that long.
fn under_config_lock<T>(
    app: &AppHandle,
    change: impl FnOnce() -> Result<T, AppError>,
) -> Result<T, AppError> {
    let _lock = tokio::task::block_in_place(|| lock_config(app))?;
    *app.state::<ConfigState>().locked() = load_config(app)?;
    change()
}

/// The game's exe among the shortcuts the installer created, and the
/// shortcut's name.
fn pick_shortcut(
    shortcuts: &[DetectedShortcut],
    prefix: &Path,
    runner_id: &str,
) -> Result<(PathBuf, Option<String>), String> {
    let add_hint = format!(
        "Add the game with `laufzeit game add --exe <exe> --prefix {} --runner {runner_id}`.",
        prefix.display()
    );
    match shortcuts {
        [shortcut] => Ok((
            PathBuf::from(&shortcut.exe_path),
            Some(shortcut.name.clone()),
        )),
        [] => Err(format!(
            "The installer created no shortcut, so the game's exe is unknown. Look for it under {}. {add_hint}",
            prefix.join("drive_c").display()
        )),
        several => Err(format!(
            "The installer created several shortcuts:\n{}\n{add_hint}",
            several
                .iter()
                .map(|s| format!("  {}: {}", s.name, s.exe_path))
                .collect::<Vec<_>>()
                .join("\n")
        )),
    }
}

#[cfg(test)]
mod tests;
