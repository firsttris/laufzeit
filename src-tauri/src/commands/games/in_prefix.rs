//! Running a program that isn't a library game in a prefix: an installer or
//! a tool.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, SystemTime};

use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use super::prefix_setup::prepare_prefix;
use super::{env_pairs, log_stdio};
use crate::commands::disc_image::{disc_installer, is_disc_image, Disc};
use crate::commands::github::read_token;
use crate::commands::logs::{new_log_file, prefix_log_dir};
use crate::commands::prefixes::known_prefix;
use crate::commands::runners::{find_runner, runner_command, wineserver_binary};
use crate::commands::shell_link::{find_recently_created_shortcuts, DetectedShortcut};
use crate::config::ConfigState;
use crate::error::AppError;
use crate::lock::LockExt;

/// What `run_installer` reports back once the installer exited.
#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct InstallerResult {
    pub(super) shortcuts: Vec<DetectedShortcut>,
    pub(super) log_path: String,
}

/// Runs an arbitrary exe (typically a game's setup/installer, as opposed to
/// the game's own exe once installed) under a chosen prefix and runner, then
/// (once the installer exits) reports any `.exe` shortcuts it created on the
/// Desktop / in the Start Menu — see `find_recently_created_shortcuts` — so
/// the frontend can offer them as the game's exe instead of making the user
/// hunt for it manually. This does not create a `Game` entry itself: that's
/// still a separate, deliberate step the frontend takes with whichever
/// candidate (or manually chosen exe) the user confirms.
///
/// Unlike `launch_wine_tool`, this is awaited rather than left detached: the
/// whole point is to know when the installer has finished so the shortcut
/// scan sees its result, and a GUI installer's own window is what the user
/// actually interacts with in the meantime, not this command.
///
/// The prefix is readied first exactly as for a game (see `prepare_prefix`),
/// since an installer is often the first thing to run in a fresh one. Its
/// output goes to a log of the prefix (see `logs::prefix_log_dir`), whose
/// path comes back along with the shortcuts, or in the error.
///
/// `exe_path` may also be a disc image, whose installer is then run.
#[tauri::command]
pub async fn run_installer(
    app: AppHandle,
    state: State<'_, ConfigState>,
    prefix_path: String,
    runner_id: String,
    exe_path: String,
) -> Result<InstallerResult, AppError> {
    // Captured before the installer runs, so the shortcut scan below only
    // picks up files it actually created (or touched) just now, not
    // pre-existing shortcuts from an earlier install into the same prefix.
    let started_at = SystemTime::now();
    // Exit status is deliberately not checked: some installers return a
    // non-zero code on perfectly successful installs (e.g. "reboot
    // recommended"), so a shortcut having appeared is a more reliable
    // success signal than the process's own exit code.
    let image = PathBuf::from(&exe_path);
    let disc = if is_disc_image(&image) {
        Some(blocking(move || Disc::mount(&image)).await?)
    } else {
        None
    };
    let program = match &disc {
        Some(disc) => disc_installer(&disc.mount_point, None)?
            .display()
            .to_string(),
        None => exe_path,
    };
    let ran = run_in_prefix(&app, &state, &prefix_path, &runner_id, &program, &[]).await;
    // A setup.exe often only starts the real installer and exits: the
    // prefix's wineserver runs until everything in it has ended.
    if let Ok(ran) = &ran {
        let ended = prefix_wineserver(&app, &runner_id, &ran.prefix, "-w");
        if disc.is_some() {
            // The disc is needed until then.
            ended.await;
        } else {
            let found = shortcuts_settle(&ran.prefix, started_at);
            futures_util::future::select(Box::pin(ended), Box::pin(found)).await;
        }
    }
    if let Some(disc) = disc {
        let _ = tokio::task::spawn_blocking(move || drop(disc)).await;
    }
    let ran = ran?;
    Ok(InstallerResult {
        shortcuts: find_recently_created_shortcuts(&ran.prefix, started_at),
        log_path: ran.log_path.display().to_string(),
    })
}

/// Waits until the installer has made shortcuts, and no more for a while. It
/// may well run on then: many start the game or its launcher at the end.
async fn shortcuts_settle(prefix: &Path, since: SystemTime) {
    let mut before = 0;
    let mut steady = 0;
    while steady < 3 {
        let found = find_recently_created_shortcuts(prefix, since).len();
        steady = if found > 0 && found == before {
            steady + 1
        } else {
            0
        };
        before = found;
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

/// Runs what waits on other programs (udisks) off the async threads.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|e| e.to_string())?
}

/// Runs the prefix's wineserver with `flag`: `-w` waits until nothing runs
/// in the prefix anymore, `-k` ends what does. Not being able to isn't an
/// error: after `-w`, the shortcuts found are what there is so far.
pub(crate) async fn prefix_wineserver(app: &AppHandle, runner_id: &str, prefix: &Path, flag: &str) {
    let runners_dir = app.state::<ConfigState>().locked().runners_dir.clone();
    let Ok(runner) = find_runner(&runners_dir, runner_id) else {
        return;
    };
    let Ok(wineserver) = wineserver_binary(&runner.path) else {
        return;
    };
    let prefix = prefix.display().to_string();
    let _ = runner_command(&wineserver, [("WINEPREFIX", prefix.as_str())])
        .arg(flag)
        .status()
        .await;
}

/// A program `run_in_prefix` ran to its end.
pub(crate) struct PrefixRun {
    pub prefix: PathBuf,
    pub log_path: PathBuf,
    pub status: std::process::ExitStatus,
}

/// Runs `program` with `args` in a known prefix under a runner and waits for
/// it, its output going to a log of the prefix. `program` is an exe's path,
/// or the name of one of Wine's builtin programs (`regedit`, `cmd`, …). The
/// prefix is readied first exactly as for a game (see `prepare_prefix`),
/// since an installer is often the first thing to run in a fresh one.
pub(crate) async fn run_in_prefix(
    app: &AppHandle,
    state: &State<'_, ConfigState>,
    prefix_path: &str,
    runner_id: &str,
    program: &str,
    args: &[String],
) -> Result<PrefixRun, AppError> {
    let (runners_dir, prefix) = {
        let config = state.locked();
        (
            config.runners_dir.clone(),
            known_prefix(&config, prefix_path)?,
        )
    };
    let token = read_token(state);

    let runner = find_runner(&runners_dir, runner_id)?;
    let log_path = new_log_file(&prefix_log_dir(app, &prefix)?)?;
    let log_path_string = log_path.display().to_string();

    let prepared = prepare_prefix(app, token.as_deref(), &runner, &prefix, &log_path, &|| {})
        .await
        .map_err(|e| AppError::WithLogDetails {
            message: e,
            log_path: log_path_string.clone(),
        })?;
    let exe = PathBuf::from(program);
    let mut command = runner_command(&prepared.binary, env_pairs(&prepared.env));
    command.arg(&exe).args(args);
    // Installers commonly expect to run from their own directory (sibling
    // data files, relative paths) — mirrors how a user would run it by hand.
    // A builtin's bare name has no directory.
    if let Some(parent) = exe.parent().filter(|parent| parent.is_dir()) {
        command.current_dir(parent);
    }

    let (out, err) = log_stdio(&log_path)?;
    let status = command
        .stdin(Stdio::null())
        .stdout(out)
        .stderr(err)
        .status()
        .await
        .map_err(|e| AppError::SetupLaunchFailed {
            error: e.to_string(),
            log_path: log_path_string,
        })?;

    Ok(PrefixRun {
        prefix,
        log_path,
        status,
    })
}
