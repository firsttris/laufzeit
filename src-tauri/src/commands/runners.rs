use crate::error::AppError;
use std::cmp::Ordering;
use std::fs;
use std::path::{Path, PathBuf};

use tauri::{AppHandle, State};
use tokio::process::Command;

use crate::commands::games::{launch_marker, GAME_ID_VAR};
use crate::commands::latest_runners::follow_latest;
use crate::commands::umu::ensure_umu;
use crate::config::ConfigState;
use crate::host_env::host_command;
use crate::lock::LockExt;
use crate::models::{Runner, RunnerKind};

/// Identifies a runner build by looking for known executables inside its folder.
/// Returns `None` for folders that match neither layout, so they're skipped
/// rather than surfaced as a broken entry.
fn detect_runner_kind(runner_dir: &Path) -> Option<RunnerKind> {
    if runner_dir.join("proton").is_file() {
        return Some(RunnerKind::Proton);
    }
    if runner_dir.join("bin/wine").is_file() || runner_dir.join("files/bin/wine").is_file() {
        return Some(RunnerKind::Wine);
    }
    None
}

/// Runner names compared with their numbers as numbers, as the window's
/// install dialog does: GE-Proton10-4 is newer than GE-Proton9-27.
pub(crate) fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let number = |chars: &mut std::iter::Peekable<std::str::Chars>| {
                    let mut digits = String::new();
                    while let Some(c) = chars.peek().copied().filter(char::is_ascii_digit) {
                        digits.push(c);
                        chars.next();
                    }
                    digits.trim_start_matches('0').to_string()
                };
                let (x, y) = (number(&mut a), number(&mut b));
                let order = x.len().cmp(&y.len()).then_with(|| x.cmp(&y));
                if order != Ordering::Equal {
                    return order;
                }
            }
            (Some(x), Some(y)) => {
                let order = x.to_ascii_lowercase().cmp(&y.to_ascii_lowercase());
                if order != Ordering::Equal {
                    return order;
                }
                a.next();
                b.next();
            }
        }
    }
}

/// Whether a part of a runner's name says it came before the release:
/// `rc2` in `12.0-rc2`.
fn is_prerelease(part: &str) -> bool {
    ["alpha", "beta", "rc"].iter().any(|word| {
        part.strip_prefix(word)
            .is_some_and(|rest| rest.chars().all(|c| c.is_ascii_digit() || c == '.'))
    })
}

/// `natural_cmp`, with a pre-release before its release: 12.0-rc2 is older
/// than 12.0.
pub(crate) fn version_cmp(a: &str, b: &str) -> Ordering {
    let split = |name: &str| {
        let (pre, release): (Vec<_>, Vec<_>) =
            name.split('-').partition(|part| is_prerelease(part));
        (release.join("-"), pre.join("-"))
    };
    let ((a, a_pre), (b, b_pre)) = (split(a), split(b));
    natural_cmp(&a, &b)
        .then_with(|| a_pre.is_empty().cmp(&b_pre.is_empty()))
        .then_with(|| natural_cmp(&a_pre, &b_pre))
}

/// What a runner's versions have in common: its name without the numbers.
/// `GE-Proton10-4` is a `GE-Proton`, `proton-cachyos-10.0-20260102-slr-x86_64`
/// a `proton-cachyos-slr-x86_64`. The part for the processor stays whole, as
/// a build for another one may not run here. Empty for a name that is only a
/// version, as Kron4ek's Wine builds have it.
pub(crate) fn family_of(name: &str) -> String {
    name.split('-')
        .filter(|part| !is_prerelease(part))
        .map(|part| {
            if part.starts_with("x86") || part.starts_with("amd64") || part.starts_with("wow64") {
                part
            } else {
                part.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.')
            }
        })
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

/// The newest of `family` among `runners`.
pub(crate) fn newest_of<'a>(runners: &'a [Runner], family: &str) -> Option<&'a Runner> {
    runners
        .iter()
        .filter(|r| r.family == family)
        .max_by(|a, b| version_cmp(&a.name, &b.name))
}

/// The runner a game gets unless one is given: the newest Proton, or
/// the newest runner of any kind without one.
pub(crate) fn default_runner(runners: &[Runner]) -> Option<&Runner> {
    let newest = |kind: Option<RunnerKind>| {
        runners
            .iter()
            .filter(|r| kind.is_none_or(|kind| r.kind == kind))
            .max_by(|a, b| version_cmp(&a.name, &b.name))
    };
    newest(Some(RunnerKind::Proton)).or_else(|| newest(None))
}

/// Scans `runners_dir` for valid runner folders. Shared by `list_runners` and
/// `find_runner` so both see the exact same set of recognized runners.
pub fn scan_runners(runners_dir: &Path) -> Result<Vec<Runner>, String> {
    if !runners_dir.exists() {
        return Ok(Vec::new());
    }

    let entries =
        fs::read_dir(runners_dir).map_err(|e| format!("Could not read runners directory: {e}"))?;

    let mut runners = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| format!("Could not read directory entry: {e}"))?;
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(kind) = detect_runner_kind(&path) else {
            continue;
        };
        let id = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        runners.push(Runner {
            family: family_of(&id),
            latest: false,
            id: id.clone(),
            name: id,
            path,
            kind,
        });
    }

    runners.sort_by(|a, b| a.name.cmp(&b.name));
    let latest: Vec<bool> = runners
        .iter()
        .map(|r| newest_of(&runners, &r.family).is_some_and(|newest| newest.id == r.id))
        .collect();
    for (runner, latest) in runners.iter_mut().zip(latest) {
        runner.latest = latest;
    }
    Ok(runners)
}

/// Looks up a single runner by id, used by commands that need to resolve a
/// `runner_id` (e.g. `launch_game`) to an actual path on disk.
pub fn find_runner(runners_dir: &Path, runner_id: &str) -> Result<Runner, String> {
    scan_runners(runners_dir)?
        .into_iter()
        .find(|r| r.id == runner_id)
        .ok_or_else(|| format!("Runner '{runner_id}' not found"))
}

/// Looks for a wine-toolchain binary (`wine`/`wine64`/`wineserver`) inside a
/// runner folder, trying both plain Wine's layout and Proton's (which bundles
/// its own copy of the same tools under `files/`).
fn find_wine_tool(runner_path: &Path, name: &str) -> Result<PathBuf, String> {
    for prefix in ["bin/", "files/bin/", ""] {
        let candidate_path = runner_path.join(format!("{prefix}{name}"));
        if candidate_path.is_file() {
            return Ok(candidate_path);
        }
    }
    Err(format!(
        "No {name} binary found in runner directory {}",
        runner_path.display()
    ))
}

/// Locates the wine binary inside a runner folder, covering both plain Wine
/// builds and Proton's bundled wine. Games and tools on a Proton runner are
/// launched through umu instead (see `umu_command`); this is only still
/// used directly on a Proton runner for winetricks when that runner ships no
/// protonfixes of its own (see `install_winetricks_verbs`).
///
/// A 32-bit prefix (`win32`) needs `wine`: `wine64` refuses it, and a runner
/// built without the 32-bit half can't run it at all.
pub fn wine_binary(runner_path: &Path, win32: bool) -> Result<PathBuf, String> {
    if win32 {
        let has = |arch: &str| {
            ["lib/wine", "lib64/wine", "files/lib/wine", "dist/lib/wine"]
                .iter()
                .any(|dir| runner_path.join(dir).join(arch).is_dir())
        };
        if has("x86_64-unix") && !has("i386-unix") {
            return Err(format!(
                "The prefix is 32-bit (win32), and {} only runs 64-bit prefixes. \
                 Pick another runner or another prefix.",
                runner_path.file_name().unwrap_or_default().display()
            ));
        }
        return find_wine_tool(runner_path, "wine");
    }
    find_wine_tool(runner_path, "wine64").or_else(|_| find_wine_tool(runner_path, "wine"))
}

/// Locates `wineserver` inside a runner folder, used to shut down a running
/// game's whole wine session (see `kill_running_game`).
pub fn wineserver_binary(runner_path: &Path) -> Result<PathBuf, String> {
    find_wine_tool(runner_path, "wineserver")
}

/// Checks whether we're actually running inside a distrobox/podman container
/// with `distrobox-host-exec` available. When developing inside such a
/// container (common on immutable hosts like Bazzite, where the container is
/// used for its dev headers but lacks a full 32-bit/GPU gaming userland),
/// this lets us run wine on the host instead, transparently.
///
/// Checking `PATH` alone isn't enough: on a host that ships distrobox
/// system-wide (Bazzite does), `distrobox-host-exec` is on `PATH` even for a
/// build running natively on that same host (e.g. the packaged AppImage) —
/// routing through it there finds no bridge to connect to and just fails.
/// `/run/.containerenv` is what podman (and so distrobox) creates inside a
/// container to mark it as one, which is what we actually care about here,
/// regardless of whether this is a debug or release build.
pub(crate) fn host_exec_available() -> bool {
    Path::new("/run/.containerenv").is_file()
        && std::env::var_os("PATH")
            .map(|paths| {
                std::env::split_paths(&paths).any(|dir| dir.join("distrobox-host-exec").is_file())
            })
            .unwrap_or(false)
}

/// Builds the command used to run a runner-provided binary (wine, or the
/// `proton` wrapper script) with the given environment variables, routed
/// through `distrobox-host-exec` when available (see `host_exec_available`)
/// so it executes against the host's libraries rather than the container's.
///
/// `distrobox-host-exec` forwards argv to the host but does not forward the
/// calling process's environment, so in that case the vars are instead passed
/// as literal `env KEY=VALUE ...` arguments ahead of the binary — that always
/// works regardless of what environment host-exec itself received.
pub fn runner_command<'a>(
    binary: &Path,
    env_vars: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> Command {
    let marker = launch_marker();
    if host_exec_available() {
        let mut cmd = host_command("distrobox-host-exec");
        cmd.arg("env");
        if let Some(id) = marker {
            cmd.arg(format!("{GAME_ID_VAR}={id}"));
        }
        for (key, value) in env_vars {
            cmd.arg(format!("{key}={value}"));
        }
        cmd.arg(binary);
        cmd
    } else {
        let mut cmd = host_command(binary);
        if let Some(id) = marker {
            cmd.env(GAME_ID_VAR, id);
        }
        for (key, value) in env_vars {
            cmd.env(key, value);
        }
        cmd
    }
}

/// Builds the umu-run command (see `commands::umu`) that runs something
/// inside `prefix_path` under the Proton runner at `proton_path` — callers
/// append the exe or verb (`createprefix`, `winetricks`) and its arguments.
/// umu creates and sets up the prefix itself on first use. A Wine runner
/// goes through `prepare_prefix` and its own `wine` binary instead.
pub async fn umu_command(
    app: &AppHandle,
    token: Option<&str>,
    proton_path: &Path,
    prefix_path: &str,
) -> Result<Command, String> {
    let umu_run = ensure_umu(app, token).await?;
    let proton_path = proton_path
        .to_str()
        .ok_or_else(|| format!("Runner path is not valid UTF-8: {}", proton_path.display()))?;
    Ok(runner_command(
        &umu_run,
        [("WINEPREFIX", prefix_path), ("PROTONPATH", proton_path)],
    ))
}

#[tauri::command(async)]
pub fn list_runners(app: AppHandle, state: State<ConfigState>) -> Result<Vec<Runner>, AppError> {
    follow_latest(&app, None);
    let runners_dir = {
        let config = state.locked();
        config.runners_dir.clone()
    };
    scan_runners(&runners_dir).map_err(AppError::from)
}

/// Deletes a runner's folder — only one no game uses, so no game is left
/// pointing at a runner that's gone. A runner that's a symlink into another
/// tool's folder (e.g. Steam's `compatibilitytools.d`) only loses the link.
/// Async, since a runner is several hundred MB of files.
#[tauri::command]
pub async fn delete_runner(
    state: State<'_, ConfigState>,
    runner_id: String,
) -> Result<(), AppError> {
    // The runners directory is scanned after the lock is released, so other
    // commands don't wait on the disk.
    let (runners_dir, users) = {
        let config = state.locked();
        let users: Vec<String> = config
            .games
            .iter()
            .filter(|g| g.runner_id == runner_id)
            .map(|g| format!("„{}“", g.name))
            .collect();
        (config.runners_dir.clone(), users)
    };
    let runner = find_runner(&runners_dir, &runner_id)?;
    if !users.is_empty() {
        return Err(AppError::RunnerInUse {
            runner_name: runner.name,
            games: users.join(", "),
        });
    }
    tauri::async_runtime::spawn_blocking(move || fs::remove_dir_all(&runner.path))
        .await
        .map_err(|e| format!("Could not delete runner: {e}"))?
        .map_err(|e| format!("Could not delete runner: {e}").into())
}

#[cfg(test)]
mod tests;
