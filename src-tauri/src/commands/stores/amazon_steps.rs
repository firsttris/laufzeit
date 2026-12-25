//! What installing, updating and repairing an Amazon game takes. Nile only
//! says whether it started; whether the files are complete is looked at here.

use std::ffi::OsString;
use std::fs;
use std::path::Path;

use tauri::AppHandle;

use super::amazon::{self, manifest, Nile};
use super::download::run_watched;
use super::epic;
use super::install::install_failed;
use super::running::{ensure_not_cancelled, StoreInstalls};
use super::tools::nile;
use super::uninstall::forget_missing_amazon;
use super::watch::Watch;
use crate::error::AppError;
use crate::models::StoreKind;

/// Nile at work on a game, and the log and progress it goes to.
pub(super) struct NileRun<'a> {
    pub(super) nile: &'a Nile,
    pub(super) app_name: &'a str,
    pub(super) log_path: &'a Path,
    pub(super) installs: &'a StoreInstalls,
    pub(super) key: &'a (StoreKind, String),
}

impl NileRun<'_> {
    /// Runs an install or update; an error if files are missing after it.
    /// Trying again then gets those, and leaves the others.
    pub(super) async fn download(
        &self,
        args: Vec<OsString>,
        emit: &(dyn Fn(f64) + Sync),
    ) -> Result<(), AppError> {
        let files_dir = self.nile.files_dir();
        let before = manifest::read_manifest(&files_dir, self.app_name);
        let watch = Watch::default();
        let ran = self.run(args, emit, &watch).await;
        let missing = self.game_dir().map_or(0, |dir| {
            manifest::read_manifest(&files_dir, self.app_name)
                .map(|files| manifest::changed_files(files, before))
                .unwrap_or_default()
                .iter()
                .filter(|file| !manifest::has_its_size(file, &dir))
                .count()
        });
        if missing > 0 || watch.broken() {
            // Nile compares with this list, and would find nothing to do.
            let _ = fs::remove_file(manifest::manifest_path(&files_dir, self.app_name));
        }
        ran?;
        if missing > 0 || watch.broken() {
            return Err(self.failed(format!(
                "{} of the game's files didn't arrive in full. Try again to get them",
                missing.max(1)
            )));
        }
        Ok(())
    }

    /// Checks every file and gets the broken ones anew. Nile only starts when
    /// there are some: it wants the whole game's size as free space even to
    /// look.
    pub(super) async fn repair(
        &self,
        args: Vec<OsString>,
        emit: &(dyn Fn(f64) + Sync),
    ) -> Result<(), AppError> {
        let files = manifest::read_manifest(&self.nile.files_dir(), self.app_name);
        let broken = match (&files, self.game_dir()) {
            (Some(files), Some(dir)) => {
                let broken = self.broken_files(files, &dir, emit)?;
                if broken.is_empty() {
                    return Ok(());
                }
                Some((broken, dir))
            }
            _ => None,
        };
        let watch = Watch::default();
        self.run(args, emit, &watch).await?;
        let left = match broken {
            Some((broken, dir)) => self.broken_files(&broken, &dir, &|_| {})?.len(),
            None => 0,
        };
        if left > 0 || watch.broken() {
            return Err(self.failed(format!("{} files are still broken", left.max(1))));
        }
        Ok(())
    }

    fn broken_files(
        &self,
        files: &[manifest::ManifestFile],
        dir: &Path,
        emit: &(dyn Fn(f64) + Sync),
    ) -> Result<Vec<manifest::ManifestFile>, AppError> {
        tokio::task::block_in_place(|| {
            let total: u64 = files.iter().map(|file| file.size).sum();
            let mut done = 0;
            let mut broken = Vec::new();
            for file in files {
                ensure_not_cancelled(self.installs, self.key)?;
                if !manifest::is_intact(file, dir) {
                    broken.push(file.clone());
                }
                done += file.size;
                emit(100.0 * done as f64 / total.max(1) as f64);
            }
            Ok(broken)
        })
    }

    async fn run(
        &self,
        args: Vec<OsString>,
        emit: &(dyn Fn(f64) + Sync),
        watch: &Watch,
    ) -> Result<(), AppError> {
        let command = self.nile.command(args);
        run_watched(
            command,
            "Nile",
            self.log_path,
            self.installs,
            self.key,
            emit,
            watch,
        )
        .await
    }

    fn game_dir(&self) -> Option<std::path::PathBuf> {
        fs::read_to_string(self.nile.files_dir().join("installed.json"))
            .ok()
            .and_then(|json| amazon::parse_installed(&json, self.app_name).ok().flatten())
    }

    fn failed(&self, message: String) -> AppError {
        install_failed(StoreKind::Amazon, self.log_path, message)
    }
}

/// Installs an Amazon game; what it starts and what to install first are in
/// its `fuel.json`.
pub(super) async fn install_amazon(
    app: &AppHandle,
    app_name: &str,
    install_dir: &Path,
    log_path: &Path,
    installs: &StoreInstalls,
    key: &(StoreKind, String),
    emit: &(dyn Fn(f64) + Sync),
) -> Result<epic::InstalledGame, AppError> {
    let nile = nile(app).await?;
    forget_missing_amazon(&nile, app_name).await;
    let run = NileRun {
        nile: &nile,
        app_name,
        log_path,
        installs,
        key,
    };
    let args = amazon::install_args(app_name, install_dir);
    run.download(args, emit).await?;
    amazon_installed(&nile, app_name, log_path)
}

/// The game Nile just installed or updated.
pub(super) fn amazon_installed(
    nile: &Nile,
    app_name: &str,
    log_path: &Path,
) -> Result<epic::InstalledGame, AppError> {
    // Nile also exits with 0 when it gave up (not enough disk space, say);
    // a finished install is listed in its `installed.json`.
    let installed = fs::read_to_string(nile.files_dir().join("installed.json"))
        .ok()
        .and_then(|json| amazon::parse_installed(&json, app_name).ok().flatten());
    let Some(game_dir) = installed else {
        return Err(install_failed(
            StoreKind::Amazon,
            log_path,
            format!("{app_name} is not installed after the install finished"),
        ));
    };
    let fuel_path = game_dir.join("fuel.json");
    let fuel = fs::read_to_string(&fuel_path)
        .map_err(|e| format!("Could not read {}: {e}", fuel_path.display()))
        .and_then(|raw| amazon::parse_fuel(&raw))?;
    let exe_path = amazon::fuel_exe(&fuel, &game_dir)
        .ok_or_else(|| format!("{} names no executable", fuel_path.display()))?;
    Ok(epic::InstalledGame {
        install_path: game_dir,
        exe_path,
        prerequisites: amazon::post_install(&fuel),
    })
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::super::amazon::manifest::tests::manifest;
    use super::*;
    use crate::test_util::TestDir;

    /// A game with a complete `a.bin`, and `b.bin` with `content`, after
    /// `run` with a Nile that does `script`.
    fn with_nile(
        content: &str,
        script: &str,
        run: impl AsyncFn(NileRun<'_>) -> Result<(), AppError>,
    ) -> (Result<(), AppError>, bool, bool) {
        let dir = TestDir::new("nile");
        let game = dir.join("game");
        let files = dir.join("nile");
        fs::create_dir_all(files.join("manifests")).unwrap();
        fs::create_dir_all(&game).unwrap();
        let list = manifest(&[("a.bin", b"aaaa"), ("b.bin", b"bbbb")]);
        fs::write(files.join("manifests/1.new"), &list).unwrap();
        fs::write(game.join("a.bin"), "aaaa").unwrap();
        fs::write(game.join("b.bin"), content).unwrap();
        let installed = serde_json::json!([{ "id": "1", "path": game }]);
        fs::write(files.join("installed.json"), installed.to_string()).unwrap();
        let binary = dir.join("tool");
        let script = format!(
            "#!/bin/sh\ntouch '{0}/ran'\ncd '{0}'\n{script}\n",
            dir.display()
        );
        fs::write(&binary, script).unwrap();
        fs::set_permissions(&binary, fs::Permissions::from_mode(0o755)).unwrap();
        let log = dir.join("log");
        fs::write(&log, "").unwrap();
        let installs = StoreInstalls::default();
        let key = (StoreKind::Amazon, "1".to_string());
        let _slot = installs.start(&key).ok().unwrap();
        let nile = Nile {
            binary,
            config_dir: dir.to_path_buf(),
        };
        let result = tauri::async_runtime::block_on(run(NileRun {
            nile: &nile,
            app_name: "1",
            log_path: &log,
            installs: &installs,
            key: &key,
        }));
        let listed = files.join("manifests/1").exists();
        (result, listed, dir.join("ran").exists())
    }

    const LISTS_IT: &str = "cp nile/manifests/1.new nile/manifests/1";

    #[test]
    fn a_download_that_was_cut_off_isnt_an_install() {
        let install = async |run: NileRun<'_>| run.download(vec!["install".into()], &|_| {}).await;
        let (result, listed, _) = with_nile("bb", LISTS_IT, install);
        assert!(matches!(result, Err(AppError::StoreInstallFailed { .. })));
        assert!(!listed, "the next try would download nothing");
        let (result, listed, _) = with_nile("bbbb", LISTS_IT, install);
        assert!(result.is_ok() && listed);
        let wrong = format!("{LISTS_IT}; echo 'Checksum error for b.bin'");
        assert!(with_nile("xxxx", &wrong, install).0.is_err());
    }

    #[test]
    fn a_repair_finds_broken_files() {
        let repair = async |run: NileRun<'_>| {
            let files = run.nile.files_dir().join("manifests");
            fs::copy(files.join("1.new"), files.join("1")).unwrap();
            run.repair(vec!["verify".into()], &|_| {}).await
        };
        let no_space = "echo 'ERROR [DOWNLOAD]:\tNot enough space available' >&2";
        let (result, _, ran) = with_nile("bbbb", no_space, repair);
        assert!(result.is_ok() && !ran, "nothing is broken");
        let (result, _, _) = with_nile("xxxx", no_space, repair);
        assert!(matches!(result, Err(AppError::StoreDiskFull { .. })));
        let (result, _, _) = with_nile("xxxx", "printf bbbb > game/b.bin", repair);
        assert!(result.is_ok());
    }
}
