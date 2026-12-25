//! The user's own commands before and after a game (see `GameCommands`).

use std::path::Path;

use super::processes::GAME_ID_VAR;
use super::{append_log_note, env_pairs, log_stdio};
use crate::commands::runners::runner_command;

/// Runs the command before a game with its environment and waits for it, its
/// output in the launch's log. Whatever comes of it, the launch goes on: the
/// log tells.
pub(super) async fn run_before(
    script: &str,
    env: &[(String, String)],
    working_dir: Option<&Path>,
    log_path: &Path,
) {
    run(script, env, working_dir, log_path, true).await;
}

/// The same for the command after it. That isn't one of the game's processes
/// any more: stopping the game, which goes on for some seconds, would end it.
pub(super) async fn run_after(
    script: &str,
    env: &[(String, String)],
    working_dir: Option<&Path>,
    log_path: &Path,
) {
    run(script, env, working_dir, log_path, false).await;
}

async fn run(
    script: &str,
    env: &[(String, String)],
    working_dir: Option<&Path>,
    log_path: &Path,
    of_the_game: bool,
) {
    if script.trim().is_empty() {
        return;
    }
    append_log_note(log_path, &format!("[laufzeit] Running: {script}\n"));
    let Ok((log_out, log_err)) = log_stdio(log_path) else {
        return;
    };
    let mut command = runner_command(Path::new("sh"), env_pairs(env));
    if let Some(dir) = working_dir {
        command.current_dir(dir);
    }
    if !of_the_game {
        command.env_remove(GAME_ID_VAR);
    }
    let result = command
        .args(["-c", script])
        .stdin(std::process::Stdio::null())
        .stdout(log_out)
        .stderr(log_err)
        // A cancelled launch doesn't leave it behind.
        .kill_on_drop(true)
        .status()
        .await;
    match result {
        Ok(status) if status.success() => {}
        Ok(status) => append_log_note(log_path, &format!("[laufzeit] It ended with {status}\n")),
        Err(e) => append_log_note(log_path, &format!("[laufzeit] Could not run it: {e}\n")),
    }
}
