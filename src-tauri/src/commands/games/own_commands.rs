//! The user's own commands before and after a game (see `GameCommands`).

use std::path::Path;

use super::{append_log_note, env_pairs, log_stdio};
use crate::commands::runners::runner_command;

/// Runs `script` with the game's environment and waits for it, its output in
/// the launch's log. Whatever comes of it, the launch goes on: the log tells.
pub(super) async fn run(
    script: &str,
    env: &[(String, String)],
    working_dir: Option<&Path>,
    log_path: &Path,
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
