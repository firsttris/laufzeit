//! Running a store's tool for as long as its download takes: its output into
//! the log, its progress to the window, and an end to one that can't go on.

use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};

use super::epic;
use super::install::install_failed;
use super::running::{ensure_not_cancelled, StoreInstalls};
use super::watch::Watch;
use crate::error::AppError;
use crate::lock::LockExt;
use crate::models::StoreKind;

/// How long a cancelled tool gets to end by itself.
const STOP_PATIENCE: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 10 });

/// How often progress goes to the frontend at most.
const PROGRESS_INTERVAL: Duration = Duration::from_millis(250);

/// Copies a tool's output into its log, line by line, reporting progress
/// lines on the way.
async fn follow_output(
    output: impl AsyncRead + Unpin,
    log: Arc<Mutex<fs::File>>,
    watch: &Watch,
    on_progress: impl Fn(f64),
) {
    let mut output = BufReader::new(output);
    let mut bytes = Vec::new();
    // Not `lines`, which ends at the first one that isn't UTF-8: the tool
    // would then write to a closed pipe.
    while let Ok(chunk) = output.fill_buf().await {
        if chunk.is_empty() {
            break;
        }
        // A line that a tool rewrites in place ends with a `\r`.
        let end = chunk.iter().position(|byte| matches!(byte, b'\r' | b'\n'));
        let read = end.map_or(chunk.len(), |at| at + 1);
        let rewritten = end.is_some_and(|at| chunk[at] == b'\r');
        bytes.extend_from_slice(&chunk[..read]);
        output.consume(read);
        if end.is_none() {
            continue;
        }
        let line = String::from_utf8_lossy(&bytes);
        let line = line.trim_end_matches(['\r', '\n']);
        let progress = epic::parse_progress(line);
        // Only its last state goes into the log; and a `\r` in any other
        // line is part of it.
        if rewritten && progress.is_none() {
            continue;
        }
        if watch.line(line, progress) && !rewritten {
            let _ = writeln!(log.locked(), "{line}");
        }
        if let Some(percent) = progress {
            on_progress(percent);
        }
        bytes.clear();
    }
    if !bytes.is_empty() {
        let _ = writeln!(
            log.locked(),
            "{}",
            String::from_utf8_lossy(&bytes).trim_end()
        );
    }
}

/// `run_watched` for a tool nothing more is asked about.
pub(super) async fn run_install(
    command: tokio::process::Command,
    tool_name: &str,
    log_path: &Path,
    installs: &StoreInstalls,
    key: &(StoreKind, String),
    emit: &(dyn Fn(f64) + Sync),
) -> Result<(), AppError> {
    let watch = Watch::default();
    run_watched(command, tool_name, log_path, installs, key, emit, &watch).await
}

/// Runs a store tool's install, its output into the log and its progress
/// to `emit`.
pub(super) async fn run_watched(
    mut command: tokio::process::Command,
    tool_name: &str,
    log_path: &Path,
    installs: &StoreInstalls,
    key: &(StoreKind, String),
    emit: &(dyn Fn(f64) + Sync),
    watch: &Watch,
) -> Result<(), AppError> {
    let log = fs::OpenOptions::new()
        .append(true)
        .open(log_path)
        .map_err(|e| format!("Could not open log file: {e}"))?;
    let log = Arc::new(Mutex::new(log));
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        // Its own process group, so cancelling stops its download workers
        // along with it.
        .process_group(0)
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| format!("Could not start {tool_name}: {e}"))?;
    if let Some(install) = installs.0.locked().get_mut(key) {
        install.pid = child.id();
        // Cancelled before there was a process to stop (while the tool
        // looked the game up, say): stopped right away, as a cancel would.
        if install.cancelled {
            install.stop();
        }
    }

    let last_emit = Mutex::new(None::<Instant>);
    let on_progress = |percent: f64| {
        if let Some(install) = installs.0.locked().get_mut(key) {
            // The redistributables' own run doesn't start over.
            install.percent = install.percent.max(percent);
        }
        let mut last = last_emit.locked();
        if last.is_none_or(|at| at.elapsed() >= PROGRESS_INTERVAL) {
            *last = Some(Instant::now());
            emit(percent);
        }
    };
    let stdout = child.stdout.take().expect("stdout is piped");
    let stderr = child.stderr.take().expect("stderr is piped");
    let output = futures_util::future::join(
        follow_output(stdout, log.clone(), watch, &on_progress),
        follow_output(stderr, log.clone(), watch, &on_progress),
    );
    tokio::pin!(output);
    let mut stopping: Option<Instant> = None;
    while tokio::time::timeout(Duration::from_secs(1), &mut output)
        .await
        .is_err()
    {
        let active = installs.0.locked();
        let Some(install) = active.get(key) else {
            continue;
        };
        if install.cancelled || watch.gives_up() {
            // Asked first: killed, Legendary would leave its shared memory
            // behind. A tool that hangs doesn't react to that.
            match stopping {
                None => {
                    // Cancelling has asked already.
                    if !install.cancelled {
                        install.stop();
                    }
                    stopping = Some(Instant::now());
                }
                Some(since) if since.elapsed() > STOP_PATIENCE => {
                    install.signal(libc::SIGKILL);
                }
                Some(_) => {}
            }
        }
    }
    let status = child
        .wait()
        .await
        .map_err(|e| format!("{tool_name} failed: {e}"))?;
    // Its number may go to any other process now.
    if let Some(install) = installs.0.locked().get_mut(key) {
        install.pid = None;
    }

    ensure_not_cancelled(installs, key)?;
    if watch.unwritten() {
        return Err(install_failed(
            key.0,
            log_path,
            "Some of the game's files couldn't be written".to_string(),
        ));
    }
    if watch.gives_up() {
        return Err(AppError::StoreUnreachable {
            store: key.0.display_name().to_string(),
        });
    }
    if !status.success() {
        return Err(install_failed(
            key.0,
            log_path,
            format!("{tool_name} exited with {status}"),
        ));
    }
    Ok(())
}
