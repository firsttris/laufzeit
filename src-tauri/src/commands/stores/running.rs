//! Installs that are running: one at a time per store, also across
//! Laufzeit's processes, with their progress, log and cancelling.

use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};

use super::epic;
use super::install::install_failed;
use super::library::title_of;
use super::tools::store_dir;
use crate::error::AppError;
use crate::lock::LockExt;
use crate::models::{StoreKind, StoreLink};

#[derive(Clone, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct StoreInstallProgressPayload {
    pub store: StoreKind,
    pub app_name: String,
    /// 0–100; 0 until the download itself has begun.
    pub percent: f64,
}

/// A running install, so a second one isn't started for the same game and
/// a reloaded window can show the ones still going.
pub(super) struct ActiveInstall {
    pub(super) pid: Option<u32>,
    pub(super) percent: f64,
    pub(super) cancelled: bool,
}

/// The installs in progress, by store and game, and whether Laufzeit is
/// quitting, from when on none starts. Only changed while the installs are
/// locked.
#[derive(Default)]
pub struct StoreInstalls(
    pub(super) Mutex<HashMap<(StoreKind, String), ActiveInstall>>,
    AtomicBool,
);

impl StoreInstalls {
    /// How many installs run in this process.
    pub fn count(&self) -> usize {
        self.0.locked().len()
    }

    /// Enters an install. The error is the store's other running one, or
    /// `None` when Laufzeit is quitting.
    pub(super) fn start(
        &self,
        key: &(StoreKind, String),
    ) -> Result<InstallSlot<'_>, Option<String>> {
        let mut active = self.0.locked();
        if self.1.load(Ordering::SeqCst) {
            return Err(None);
        }
        if let Some((_, other)) = active.keys().find(|(store, _)| *store == key.0) {
            return Err(Some(other.clone()));
        }
        active.insert(
            key.clone(),
            ActiveInstall {
                pid: None,
                percent: 0.0,
                cancelled: false,
            },
        );
        Ok(InstallSlot {
            installs: self,
            key: key.clone(),
        })
    }

    /// `start`, with its refusals as errors to show.
    pub(super) fn enter(
        &self,
        app: &AppHandle,
        key: &(StoreKind, String),
    ) -> Result<InstallSlot<'_>, AppError> {
        self.start(key).map_err(|other| match other {
            Some(other) => AppError::StoreInstallRunning {
                title: title_of(app, key.0, other),
            },
            // Laufzeit is quitting.
            None => AppError::StoreInstallCancelled,
        })
    }

    /// See `end_all_installs`.
    pub(super) async fn end_all(&self) {
        {
            let mut active = self.0.locked();
            // The window starts the next one waiting as soon as one ends.
            self.1.store(true, Ordering::SeqCst);
            for install in active.values_mut() {
                install.cancelled = true;
                install.stop();
            }
        }
        let deadline = Instant::now() + Duration::from_secs(5);
        while !self.0.locked().is_empty() && Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        for install in self.0.locked().values() {
            install.signal(libc::SIGKILL);
        }
    }
}

#[tauri::command]
pub fn list_store_installs(installs: State<StoreInstalls>) -> Vec<StoreInstallProgressPayload> {
    installs
        .0
        .locked()
        .iter()
        .map(|((store, app_name), install)| StoreInstallProgressPayload {
            store: *store,
            app_name: app_name.clone(),
            percent: install.percent,
        })
        .collect()
}

/// Stops an install. What was downloaded stays, and installing again
/// continues from there.
#[tauri::command]
pub fn cancel_store_install(
    installs: State<StoreInstalls>,
    store: StoreKind,
    app_name: String,
) -> Result<(), AppError> {
    let mut installs = installs.0.locked();
    let Some(install) = installs.get_mut(&(store, app_name)) else {
        return Ok(());
    };
    install.cancelled = true;
    install.stop();
    Ok(())
}

/// Stops every install and waits until its tool is gone, so none goes on
/// downloading without a Laufzeit. Bounded: quitting doesn't wait for a tool
/// that hangs, it's killed.
pub async fn end_all_installs(app: &AppHandle) {
    app.state::<StoreInstalls>().end_all().await;
}

impl ActiveInstall {
    pub(super) fn stop(&self) {
        self.signal(libc::SIGTERM);
    }

    /// The tool runs in a process group of its own (see `run_install`), which
    /// includes its download workers.
    pub(super) fn signal(&self, signal: libc::c_int) {
        if let Some(pid) = self.pid {
            unsafe {
                libc::kill(-(pid as libc::pid_t), signal);
            }
        }
    }
}

/// Takes `install` out of `StoreInstalls` when the install ends, however
/// it ends.
pub(super) struct InstallSlot<'a> {
    pub(super) installs: &'a StoreInstalls,
    pub(super) key: (StoreKind, String),
}

impl Drop for InstallSlot<'_> {
    fn drop(&mut self) {
        self.installs.0.locked().remove(&self.key);
    }
}

/// How often progress goes to the frontend at most.
const PROGRESS_INTERVAL: Duration = Duration::from_millis(250);

/// Copies a tool's output into its log, line by line, reporting progress
/// lines on the way.
async fn follow_output(
    output: impl AsyncRead + Unpin,
    log: Arc<Mutex<fs::File>>,
    on_progress: impl Fn(f64),
) {
    use std::io::Write;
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
        if !rewritten {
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

fn install_lock_path(app: &AppHandle, store: StoreKind) -> Result<PathBuf, String> {
    Ok(store_dir(app, store)?.join("install.lock"))
}

fn open_install_lock(path: &Path) -> Result<fs::File, String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
    }
    fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(path)
        .map_err(|e| format!("Could not open {}: {e}", path.display()))
}

/// Takes a store's install lock for `app_name`, held until the returned
/// file is dropped (or the process ends, however it ends).
pub(crate) fn claim_install_lock(
    path: &Path,
    app_name: &str,
) -> Result<Result<fs::File, String>, String> {
    let mut file = open_install_lock(path)?;
    match file.try_lock() {
        Ok(()) => {
            // Who holds it, for the others' messages.
            let _ = file.set_len(0);
            let _ = file.write_all(app_name.as_bytes());
            Ok(Ok(file))
        }
        Err(fs::TryLockError::WouldBlock) => Ok(Err(fs::read_to_string(path).unwrap_or_default())),
        Err(fs::TryLockError::Error(e)) => Err(format!("Could not lock {}: {e}", path.display())),
    }
}

pub(super) fn claim_store_install(
    app: &AppHandle,
    store: StoreKind,
    app_name: &str,
) -> Result<fs::File, AppError> {
    match claim_install_lock(&install_lock_path(app, store)?, app_name)? {
        Ok(file) => Ok(file),
        Err(other) => Err(AppError::StoreInstallRunning {
            title: title_of(app, store, other),
        }),
    }
}

/// Refuses a launch while the game's files change: its update or repair, here
/// or in another Laufzeit.
pub fn ensure_not_changing(app: &AppHandle, link: &StoreLink) -> Result<(), AppError> {
    match install_running(app, link.store) {
        Some(app_name) if app_name == link.app_name => Err(AppError::StoreBusy {
            title: title_of(app, link.store, app_name),
        }),
        _ => Ok(()),
    }
}

/// The game being installed, updated or repaired from this store, here or
/// in another Laufzeit, if one is.
pub(super) fn install_running(app: &AppHandle, store: StoreKind) -> Option<String> {
    let path = install_lock_path(app, store).ok()?;
    if !path.exists() {
        return None;
    }
    claim_install_lock(&path, "").ok()?.err()
}

/// Runs a store tool's install, its output into the log and its progress
/// to `emit`.
pub(super) async fn run_install(
    mut command: tokio::process::Command,
    tool_name: &str,
    log_path: &Path,
    installs: &StoreInstalls,
    key: &(StoreKind, String),
    emit: &(dyn Fn(f64) + Sync),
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
    futures_util::future::join(
        follow_output(stdout, log.clone(), &on_progress),
        follow_output(stderr, log.clone(), &on_progress),
    )
    .await;
    let status = child
        .wait()
        .await
        .map_err(|e| format!("{tool_name} failed: {e}"))?;
    // Its number may go to any other process now.
    if let Some(install) = installs.0.locked().get_mut(key) {
        install.pid = None;
    }

    ensure_not_cancelled(installs, key)?;
    if !status.success() {
        return Err(install_failed(
            key.0,
            log_path,
            format!("{tool_name} exited with {status}"),
        ));
    }
    Ok(())
}

/// `StoreInstallCancelled` once the install was cancelled, for the steps
/// after the download that no process of its own stands for.
pub(super) fn ensure_not_cancelled(
    installs: &StoreInstalls,
    key: &(StoreKind, String),
) -> Result<(), AppError> {
    if installs.0.locked().get(key).is_some_and(|i| i.cancelled) {
        return Err(AppError::StoreInstallCancelled);
    }
    Ok(())
}
