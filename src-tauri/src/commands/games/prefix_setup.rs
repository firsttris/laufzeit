//! Readying a prefix for its runner before anything runs in it.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tauri::AppHandle;

use super::log_stdio;
use super::wine_prefix::prepare_wine;
use crate::commands::launch_problem;
use crate::commands::runners::umu_command;
use crate::commands::umu::{ensure_umu, runtime_present};
use crate::lock::LockExt;
use crate::models::{Runner, RunnerKind};

/// Steers a prefix's Windows user profile into `drive_c/users/steamuser`
/// instead of the real Linux username, by pre-creating that directory and
/// symlinking the real username to it before wineboot ever runs — wineboot
/// then transparently populates the profile through the symlink instead of
/// creating a separate one. Proton's own prefixes are already laid out this
/// way (Valve's `steamuser` is a fixed pseudo-account, not the host's real
/// user), and plenty of games — plus some anti-cheat systems — hardcode
/// "steamuser" as the expected profile name regardless of which
/// compatibility layer actually launched them, so a profile created under
/// the real username can break them (see PortProton's
/// `check_dirs_and_files_in_pfx`, which does the same thing).
///
/// A no-op once `drive_c/users/<username>` exists as its own real directory
/// or symlink — imported from elsewhere, or already initialized before this
/// existed — so this never clobbers a prefix's actual profile.
///
/// `pub(crate)`: `commands::winetricks` needs this too, since winetricks can
/// be the very first thing to touch a fresh prefix (installing dependencies
/// before ever launching the game once) and implicitly runs wineboot itself.
pub(crate) fn steer_profile_to_steamuser(prefix_path: &Path) -> Result<(), String> {
    steer_profiles_to_steamuser(prefix_path, &profile_user_names())
}

/// The names Wine may pick for the prefix's user profile: the account name
/// from the password database, which is what Wine asks, and `$USER`, which
/// differs from it under `sudo -u`, in some containers or when set by hand.
fn profile_user_names() -> Vec<OsString> {
    let mut names: Vec<OsString> = account_name().into_iter().collect();
    if let Some(user) = std::env::var_os("USER").filter(|user| !user.is_empty()) {
        if !names.contains(&user) {
            names.push(user);
        }
    }
    names
}

/// The name of the account this process runs as, via getpwuid_r(3).
pub(super) fn account_name() -> Option<OsString> {
    use std::ffi::CStr;
    use std::os::unix::ffi::OsStrExt;

    let mut buf = vec![0 as libc::c_char; 4096];
    // SAFETY: an all-zero passwd is a valid value (null pointers, zero ids)
    // for getpwuid_r to fill in.
    let mut pwd: libc::passwd = unsafe { std::mem::zeroed() };
    let mut result: *mut libc::passwd = std::ptr::null_mut();
    // SAFETY: every pointer is valid for the duration of the call, and
    // `buf.len()` is the buffer's real size; getuid(2) can't fail.
    let rc = unsafe {
        libc::getpwuid_r(
            libc::getuid(),
            &mut pwd,
            buf.as_mut_ptr(),
            buf.len(),
            &mut result,
        )
    };
    if rc != 0 || result.is_null() || pwd.pw_name.is_null() {
        return None;
    }
    // SAFETY: on success `pw_name` points to a NUL-terminated string inside
    // `buf`, which is still alive here.
    let name = unsafe { CStr::from_ptr(pwd.pw_name) };
    (!name.is_empty()).then(|| std::ffi::OsStr::from_bytes(name.to_bytes()).to_owned())
}

pub(super) fn steer_profiles_to_steamuser(
    prefix_path: &Path,
    usernames: &[OsString],
) -> Result<(), String> {
    let users_dir = prefix_path.join("drive_c/users");
    let steamuser_dir = users_dir.join("steamuser");
    fs::create_dir_all(&steamuser_dir)
        .map_err(|e| format!("Could not create {}: {e}", steamuser_dir.display()))?;

    for username in usernames.iter().filter(|name| *name != "steamuser") {
        let user_dir = users_dir.join(username);
        if fs::symlink_metadata(&user_dir).is_ok() {
            continue;
        }
        std::os::unix::fs::symlink("steamuser", &user_dir)
            .map_err(|e| format!("Could not link {}: {e}", user_dir.display()))?;
    }
    Ok(())
}

/// A prefix readied to run something in under a runner (see
/// `prepare_prefix`): the binary to run it with and the environment for it.
pub(crate) struct PreparedPrefix {
    /// umu-run for a Proton runner, the runner's `wine` for a Wine runner.
    /// Both take the exe (or a builtin tool's name) as their first argument.
    pub binary: PathBuf,
    pub env: Vec<(String, String)>,
}

/// Readies `prefix_path` to run something in under `runner` — the same for
/// a game, an installer, winetricks or one of Wine's own tools, so a fresh
/// prefix gets set up the same way whichever of them comes first. Output of
/// the setup goes to `log_path`. `on_initializing` is called before a
/// first-time setup that can take minutes (a new prefix, a Steam Runtime
/// download), so a caller can say so rather than seem to hang.
///
/// The environment has `WINEPREFIX` and `WINEDLLOVERRIDES`, with
/// `winemenubuilder.exe` disabled unconditionally: wine's default behavior
/// of registering .desktop entries and file associations for whatever runs
/// in the prefix is never wanted here, since this app is itself the game's
/// launcher/menu. Proton appends its own overrides to this rather than
/// replacing it.
pub(crate) async fn prepare_prefix(
    app: &AppHandle,
    token: Option<&str>,
    runner: &Runner,
    prefix_path: &Path,
    log_path: &Path,
    on_initializing: &(dyn Fn() + Sync),
) -> Result<PreparedPrefix, String> {
    let prefix_path_str = prefix_path
        .to_str()
        .ok_or_else(|| format!("Prefix path is not valid UTF-8: {}", prefix_path.display()))?;
    let mut env = vec![("WINEPREFIX".to_string(), prefix_path_str.to_string())];
    let mut dll_overrides = vec!["winemenubuilder.exe=".to_string()];
    let setup = prefix_setup_lock(prefix_path);
    let _setup = setup.lock().await;

    let binary = match runner.kind {
        RunnerKind::Proton => {
            env.extend(launch_problem::proton_debug_env(|name| {
                std::env::var_os(name).is_some()
            }));
            prepare_proton(
                app,
                token,
                runner,
                prefix_path,
                log_path,
                on_initializing,
                &mut env,
            )
            .await?
        }
        RunnerKind::Wine => {
            // Proton turns wine's debug channels off itself unless asked to
            // log; plain Wine would write every `fixme:` into the log, which
            // costs some games noticeable performance. What tells why a game
            // didn't start stays on (see `launch_problem`). A game's own
            // `WINEDEBUG` comes later and still wins.
            env.push((
                "WINEDEBUG".to_string(),
                launch_problem::WINEDEBUG.to_string(),
            ));
            prepare_wine(
                app,
                token,
                runner,
                prefix_path,
                log_path,
                on_initializing,
                &mut dll_overrides,
            )
            .await?
        }
    };
    env.push(("WINEDLLOVERRIDES".to_string(), dll_overrides.join(";")));
    Ok(PreparedPrefix { binary, env })
}

/// Readies a Proton runner's launch and returns the binary to launch the
/// game through: umu-run (see `commands::umu`), which hands it to the
/// runner's real `proton` script inside the Steam Linux Runtime. Proton then
/// creates the prefix, keeps its DXVK/VKD3D in sync with the runner and
/// installs Mono/fonts itself, so nothing in the prefix needs setting up by
/// hand here — umu even steers the user profile to `steamuser` the same way
/// `steer_profile_to_steamuser` does for a Wine runner.
///
/// The one thing done up front is an explicit `createprefix` whenever the
/// prefix or the Steam Runtime this runner needs doesn't exist yet: both can
/// take minutes on first use (the runtime alone is several hundred MB),
/// which this surfaces as the frontend's "initializing" state instead of an
/// unexplained wait before the game appears.
async fn prepare_proton(
    app: &AppHandle,
    token: Option<&str>,
    runner: &Runner,
    prefix_path: &Path,
    log_path: &Path,
    on_initializing: &(dyn Fn() + Sync),
    env: &mut Vec<(String, String)>,
) -> Result<PathBuf, String> {
    other_setup_ends(prefix_path).await;
    let prefix_path_str = prefix_path.to_string_lossy();
    let is_set_up = || prefix_is_set_up(prefix_path) && runtime_present(&runner.path);
    if !is_set_up() {
        on_initializing();
        let umu = umu_command(app, token, &runner.path, &prefix_path_str).await?;
        create_proton_prefix(umu, prefix_path, log_path).await?;
        if !is_set_up() {
            return Err("Prefix initialization failed".to_string());
        }
    }

    env.push(("PROTONPATH".to_string(), runner.path.display().to_string()));
    ensure_umu(app, token).await
}

/// Has umu create a prefix, also one that Wine was cut off setting up.
pub(super) async fn create_proton_prefix(
    mut umu: tokio::process::Command,
    prefix_path: &Path,
    log_path: &Path,
) -> Result<(), String> {
    discard_half_setup(prefix_path)?;
    let (out, err) = log_stdio(log_path)?;
    // Exit status deliberately not checked: after setting everything up,
    // GE-Proton still tries to launch the empty exe `createprefix` hands
    // it and exits 1 on "file not found", even on complete success.
    umu.arg("createprefix")
        .stdout(out)
        .stderr(err)
        .status()
        .await
        .map_err(|e| format!("Could not initialize prefix: {e}"))?;
    let _ = fs::remove_file(prefix_path.join(SETUP_MARKER));
    Ok(())
}

/// In a prefix while Laufzeit has Wine set it up; still there afterwards
/// only if that was cut off. Holds `SETUP_IS_UPDATE` for a prefix that was
/// complete before.
pub(super) const SETUP_MARKER: &str = ".laufzeit-setup";
pub(super) const SETUP_IS_UPDATE: &str = "update";

/// Whether a prefix was set up completely, not just begun: a cancelled or
/// crashed setup leaves a `drive_c`, with or without a registry.
pub(super) fn prefix_is_set_up(prefix_path: &Path) -> bool {
    prefix_path.join("drive_c").is_dir()
        && prefix_path.join("system.reg").is_file()
        && !prefix_path.join(SETUP_MARKER).exists()
}

/// Whether an update of a complete prefix was cut off.
pub(super) fn update_was_cut_off(prefix_path: &Path) -> bool {
    fs::read_to_string(prefix_path.join(SETUP_MARKER)).is_ok_and(|kind| kind == SETUP_IS_UPDATE)
}

/// Waits for another Laufzeit (one of Steam's, see `launch_game_headless`)
/// that is setting the prefix up: it holds the marker locked, and ending in
/// any way unlocks it.
pub(super) async fn other_setup_ends(prefix_path: &Path) {
    let marker = prefix_path.join(SETUP_MARKER);
    while fs::File::open(&marker)
        .is_ok_and(|file| matches!(file.try_lock(), Err(fs::TryLockError::WouldBlock)))
    {
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
}

/// Removes what makes Wine take a half set up prefix for a complete one: it
/// notes the time of its `wine.inf` before it sets anything up, and saves the
/// registry when it's ended on the way. With those, `wineboot` does nothing,
/// or fails for want of `kernel32.dll`. The registry of a prefix that was
/// complete before is the user's and stays.
pub(super) fn discard_half_setup(prefix_path: &Path) -> Result<(), String> {
    // Without the marker, the registry may just not be saved yet: Wine does
    // that every 30 seconds, and a game may already run in there.
    if !prefix_path.join(SETUP_MARKER).exists() || update_was_cut_off(prefix_path) {
        return Ok(());
    }
    let files = [".update-timestamp", "system.reg", "user.reg", "userdef.reg"];
    for path in files.map(|name| prefix_path.join(name)) {
        match fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                return Err(format!("Could not remove {}: {e}", path.display()));
            }
            _ => {}
        }
    }
    Ok(())
}

/// Held while a prefix is being set up, one lock for each: two games sharing
/// a new prefix, or a game and winetricks, would otherwise both do it.
pub(super) fn prefix_setup_lock(prefix_path: &Path) -> Arc<tokio::sync::Mutex<()>> {
    static LOCKS: Mutex<BTreeMap<PathBuf, Arc<tokio::sync::Mutex<()>>>> =
        Mutex::new(BTreeMap::new());
    let mut locks = LOCKS.locked();
    locks.entry(prefix_path.to_path_buf()).or_default().clone()
}
