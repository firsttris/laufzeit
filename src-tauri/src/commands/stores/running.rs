//! Installs that are running: one at a time per store, also across
//! Laufzeit's processes, with their progress, log and cancelling.

use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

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
    let path = install_lock_path(app, store)?;
    let mut tries = 0;
    loop {
        match claim_install_lock(&path, app_name)? {
            Ok(file) => return Ok(file),
            // `install_running` in another Laufzeit holds it for a moment.
            Err(_) if tries < 5 => tries += 1,
            Err(other) => {
                return Err(AppError::StoreInstallRunning {
                    title: title_of(app, store, other),
                })
            }
        }
        std::thread::sleep(Duration::from_millis(20));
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
