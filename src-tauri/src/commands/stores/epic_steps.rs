//! What installing and updating an Epic game takes.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use serde_json::Value;
use tauri::AppHandle;

use super::download::run_watched;
use super::epic::{self, Legendary};
use super::install::install_failed;
use super::maintain::refuse_dlc;
use super::running::StoreInstalls;
use super::tools::{command_failed, epic_metadata_file, write_private};
use super::watch::Watch;
use crate::error::AppError;
use crate::models::StoreKind;

/// One of Legendary's downloads, and the log and progress it goes to.
pub(super) struct Download<'a> {
    pub(super) legendary: &'a Legendary,
    pub(super) log_path: &'a Path,
    pub(super) installs: &'a StoreInstalls,
    pub(super) key: &'a (StoreKind, String),
}

impl Download<'_> {
    /// Runs Legendary for `app_name`. After a file it couldn't write it takes
    /// that for done all the same, so its notes are put right.
    pub(super) async fn run(
        &self,
        command: tokio::process::Command,
        app_name: &str,
        emit: &(dyn Fn(f64) + Sync),
    ) -> Result<(), AppError> {
        let before = self.installed_entry(app_name);
        let watch = Watch::default();
        let result = run_watched(
            command,
            "Legendary",
            self.log_path,
            self.installs,
            self.key,
            emit,
            &watch,
        )
        .await;
        let unwritten = watch.unwritten_files();
        if !unwritten.is_empty() {
            self.distrust(app_name, &unwritten, before);
        }
        result
    }

    fn installed_entry(&self, app_name: &str) -> Option<Value> {
        let installed = read_installed(self.legendary);
        let apps: Value = serde_json::from_str(&installed).ok()?;
        apps.get(app_name).cloned()
    }

    fn distrust(&self, app_name: &str, unwritten: &BTreeSet<String>, before: Option<Value>) {
        let tmp = self.legendary.config_dir.join("tmp");
        for entry in fs::read_dir(tmp).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|ext| ext == "resume") {
                if let Ok(resume) = fs::read_to_string(&path) {
                    let _ = fs::write(&path, epic::without_unwritten(&resume, unwritten));
                }
            }
        }
        // It got to the end before it was stopped.
        if self.installed_entry(app_name) != before {
            let installed = read_installed(self.legendary);
            if let Some(installed) = epic::to_be_verified(&installed, app_name) {
                let path = self.legendary.config_dir.join("installed.json");
                let new = path.with_extension("json.new");
                if write_private(&new, installed.as_bytes()).is_ok() {
                    let _ = fs::rename(&new, &path);
                }
            }
        }
    }

    /// Installs the DLC of a game that isn't there yet and updates what is
    /// `outdated`. One that Legendary refuses doesn't stand in the way.
    pub(super) async fn dlc(
        &self,
        app: &AppHandle,
        app_name: &str,
        outdated: &BTreeSet<String>,
    ) -> Result<(), AppError> {
        let dlc = epic_dlc(app, self.legendary, app_name);
        let updates = dlc.installed.intersection(outdated);
        for dlc_name in dlc.missing.iter().chain(updates) {
            let command = self.legendary.command(epic::dlc_args(dlc_name));
            // A second run through 0 to 100 would look like starting over.
            match self.run(command, dlc_name, &|_| {}).await {
                Ok(()) | Err(AppError::StoreInstallFailed { .. }) => {}
                Err(error) => return Err(error),
            }
            if !epic::installed_apps(&read_installed(self.legendary)).contains(dlc_name) {
                refuse_dlc(app, dlc_name);
            }
        }
        Ok(())
    }
}

fn read_installed(legendary: &Legendary) -> String {
    fs::read_to_string(legendary.config_dir.join("installed.json")).unwrap_or_default()
}

/// The DLC the account owns of a game.
pub(super) struct Dlc {
    pub(super) installed: BTreeSet<String>,
    pub(super) missing: BTreeSet<String>,
}

pub(super) fn epic_dlc(app: &AppHandle, legendary: &Legendary, app_name: &str) -> Dlc {
    let assets = fs::read_to_string(legendary.config_dir.join("assets.json")).unwrap_or_default();
    let metadata = epic_metadata_file(app, app_name)
        .and_then(|path| fs::read_to_string(path).ok())
        .unwrap_or_default();
    let there = epic::installed_apps(&read_installed(legendary));
    let (installed, missing) = epic::owned_dlc(&assets, &metadata)
        .into_iter()
        .partition(|dlc| there.contains(dlc));
    Dlc { installed, missing }
}

/// The game Legendary just installed or updated.
pub(super) async fn epic_installed(
    legendary: &Legendary,
    app_name: &str,
    log_path: &Path,
) -> Result<epic::InstalledGame, AppError> {
    let json = legendary
        .output(["list-installed", "--json"])
        .await
        .map_err(|e| command_failed(StoreKind::Epic, e))?;
    // Legendary also exits with 0 when it gave up on an install (not enough
    // disk space, say), having logged why.
    epic::parse_installed(&json, app_name)?.ok_or_else(|| {
        install_failed(
            StoreKind::Epic,
            log_path,
            format!("{app_name} is not installed after the install finished"),
        )
    })
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;
    use crate::test_util::TestDir;

    #[test]
    fn a_file_that_couldnt_be_written_is_downloaded_again() {
        let dir = TestDir::new("unwritten");
        fs::create_dir_all(dir.join("tmp")).unwrap();
        fs::write(dir.join("tmp/A.resume"), "aa:one.pak\nbb:two.pak\n").unwrap();
        fs::write(dir.join("installed.json"), "{}").unwrap();
        fs::write(dir.join("log"), "").unwrap();
        let binary = dir.join("tool");
        // It says so, goes on for long, and would then be through.
        let script = "#!/bin/sh
            cd \"$LEGENDARY_CONFIG_PATH\"
            echo '{\"A\": {}}' > installed.json
            echo '[FileWorker] WARNING: failed: No space left on device' >&2
            echo '[DLManager] CRITICAL: Writing for two.pak failed!' >&2
            sleep 60";
        fs::write(&binary, script).unwrap();
        fs::set_permissions(&binary, fs::Permissions::from_mode(0o755)).unwrap();
        let installs = StoreInstalls::default();
        let key = (StoreKind::Epic, "A".to_string());
        let _slot = installs.start(&key).ok().unwrap();
        let legendary = Legendary {
            binary,
            config_dir: dir.to_path_buf(),
        };
        let download = Download {
            legendary: &legendary,
            log_path: &dir.join("log"),
            installs: &installs,
            key: &key,
        };
        let command = legendary.command(["install"]);
        let result = tauri::async_runtime::block_on(download.run(command, "A", &|_| {}));
        assert!(matches!(result, Err(AppError::StoreDiskFull { .. })));
        let resume = fs::read_to_string(dir.join("tmp/A.resume")).unwrap();
        assert_eq!(resume, "aa:one.pak\n");
        assert!(read_installed(&legendary).contains("needs_verification"));
    }
}
