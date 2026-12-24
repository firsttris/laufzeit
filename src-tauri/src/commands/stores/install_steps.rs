//! What installing takes at each store, and reading what it installed.

use std::fs;
use std::path::Path;

use tauri::AppHandle;

use super::amazon::Nile;
use super::epic::Legendary;
use super::gog::Gogdl;
use super::install::install_failed;
use super::library::file_safe;
use super::partial::log_install_path;
use super::running::{ensure_not_cancelled, run_install, StoreInstalls};
use super::tools::{command_failed, gogdl, nile, store_dir};
use super::uninstall::forget_missing_amazon;
use super::{amazon, epic, gog};
use crate::error::AppError;
use crate::models::StoreKind;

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

/// Installs a GOG game: what it needs is looked up first (its folder, its
/// redistributables), then gogdl downloads the game and the
/// redistributables, whose installers run in the prefix on the first start.
pub(super) async fn install_gog(
    app: &AppHandle,
    app_name: &str,
    install_dir: &Path,
    log_path: &Path,
    installs: &StoreInstalls,
    key: &(StoreKind, String),
    emit: &(dyn Fn(f64) + Sync),
) -> Result<epic::InstalledGame, AppError> {
    let gogdl = gogdl(app).await?;
    let plan = gog_plan(&gogdl, app_name).await?;
    if plan.folder_name.trim().is_empty() {
        return Err(command_failed(
            StoreKind::Gog,
            format!("gogdl named no install folder for {app_name}"),
        ));
    }
    // With the manifest of an earlier install that's gone from the disk,
    // gogdl only downloads what changed since then.
    if !gog::info_file(&install_dir.join(&plan.folder_name), app_name).is_file() {
        let manifests = gog::manifests_dir(&gogdl.config_dir);
        let _ = fs::remove_file(manifests.join(file_safe(app_name)));
    }
    log_install_path(log_path, &install_dir.join(&plan.folder_name));
    run_install(
        gogdl.command(gog::download_args(app_name, install_dir)),
        "gogdl",
        log_path,
        installs,
        key,
        emit,
    )
    .await?;
    let game_dir = install_dir.join(&plan.folder_name);
    gog_finish(
        app, &gogdl, app_name, &game_dir, &plan, log_path, installs, key,
    )
    .await
}

async fn gog_plan(gogdl: &Gogdl, app_name: &str) -> Result<gog::InstallPlan, AppError> {
    Ok(gog::parse_info(
        &gogdl
            .output(gog::info_args(app_name))
            .await
            .map_err(|e| command_failed(StoreKind::Gog, e))?,
    )?)
}

/// The game gogdl just updated or repaired in `game_dir`.
pub(super) async fn gog_installed(
    app: &AppHandle,
    gogdl: &Gogdl,
    app_name: &str,
    game_dir: &Path,
    log_path: &Path,
    installs: &StoreInstalls,
    key: &(StoreKind, String),
) -> Result<epic::InstalledGame, AppError> {
    let plan = gog_plan(gogdl, app_name).await?;
    gog_finish(
        app, gogdl, app_name, game_dir, &plan, log_path, installs, key,
    )
    .await
}

/// What a GOG game's folder holds once its download is done, with the
/// redistributables it needs downloaded too.
#[allow(clippy::too_many_arguments)]
async fn gog_finish(
    app: &AppHandle,
    gogdl: &Gogdl,
    app_name: &str,
    game_dir: &Path,
    plan: &gog::InstallPlan,
    log_path: &Path,
    installs: &StoreInstalls,
    key: &(StoreKind, String),
) -> Result<epic::InstalledGame, AppError> {
    let info_path = gog::info_file(game_dir, app_name);
    // gogdl also ends with 0 when it stopped early (cancelled from the
    // outside, say); a finished install has the game's info file.
    let info = fs::read_to_string(&info_path).map_err(|_| {
        install_failed(
            StoreKind::Gog,
            log_path,
            format!("{} is missing after the install", info_path.display()),
        )
    })?;
    let launch = gog::parse_play_task(&info, game_dir)?;

    // The shared redistributables (Visual C++, DirectX, …) go into one folder
    // for every GOG game; their installers run in each game's prefix.
    let mut prerequisites = Vec::new();
    if !plan.dependencies.is_empty() {
        let redist_dir = store_dir(app, StoreKind::Gog)?.join("redist");
        // gogdl deletes what it downloaded before for ids it isn't asked
        // for again, so it gets every id any installed game needed.
        let ids_file = redist_dir.join("laufzeit-ids.json");
        // Or the list Prefixr, the name Laufzeit had before, kept.
        let mut ids: Vec<String> = fs::read(&ids_file)
            .or_else(|_| fs::read(redist_dir.join("prefixr-ids.json")))
            .ok()
            .and_then(|raw| serde_json::from_slice(&raw).ok())
            .unwrap_or_default();
        ids.extend(plan.dependencies.iter().cloned());
        ids.sort();
        ids.dedup();
        let result = run_install(
            gogdl.command(gog::redist_args(&ids, &redist_dir)),
            "gogdl",
            log_path,
            installs,
            key,
            // A second run through 0 to 100 would look like starting over.
            &|_| {},
        )
        .await;
        if matches!(result, Err(AppError::StoreInstallCancelled)) {
            return Err(AppError::StoreInstallCancelled);
        }
        if result.is_ok() {
            let _ = fs::create_dir_all(&redist_dir);
            let _ = fs::write(&ids_file, serde_json::to_vec(&ids).unwrap_or_default());
        }
        let manifest = fs::read_to_string(redist_dir.join(gog::REDIST_MANIFEST));
        match (result, manifest) {
            (Ok(_), Ok(manifest)) => {
                prerequisites = gog::redist_installers(&manifest, &plan.dependencies, &redist_dir)?;
            }
            // The game is installed; without them it often runs all the
            // same, and the log says what's missing.
            (result, _) => {
                use std::io::Write;
                let reason = result.err().map_or_else(
                    || "no manifest".to_string(),
                    |e| e.localized(crate::locale::Locale::En),
                );
                if let Ok(mut log) = fs::OpenOptions::new().append(true).open(log_path) {
                    let _ = writeln!(log, "[laufzeit] Redistributables not downloaded: {reason}");
                }
            }
        }
    }
    // Cancelled while the redistributables downloaded: the game stays on
    // disk (installing again continues from it) but isn't added.
    ensure_not_cancelled(installs, key)?;
    Ok(epic::InstalledGame {
        install_path: game_dir.to_path_buf(),
        exe_path: launch.exe_path,
        prerequisites,
    })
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
    run_install(
        nile.command(amazon::install_args(app_name, install_dir)),
        "Nile",
        log_path,
        installs,
        key,
        emit,
    )
    .await?;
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
