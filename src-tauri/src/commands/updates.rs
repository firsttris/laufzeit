//! Laufzeit updating itself.
//!
//! Every release has a `latest.json` (written by release.yml, in the format
//! of Tauri's updater) with the version and, for each package, its URL and
//! signature. The signature is made with the maintainer's private key and
//! checked against `PUBLIC_KEY` before anything is installed. It also covers
//! the version and the file's name, so a manifest that passes an old release
//! off as a new one, or a .deb off as an AppImage, is refused.
//!
//! An AppImage is replaced where it lies; a .deb or .rpm is handed to the
//! system's package manager, which asks for the password. A Flatpak (or a
//! build that is none of these) can't update itself: it only says that there
//! is a new version.

use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use base64::prelude::{Engine, BASE64_STANDARD};
use futures_util::StreamExt;
use minisign_verify::{PublicKey, Signature};
use semver::Version;
use serde::{Deserialize, Serialize};
use tauri::utils::config::BundleType;
use tauri::utils::platform::bundle_type;
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::AsyncWriteExt;

use crate::commands::about::release_url;
use crate::commands::games::{own_executable_path, LaunchingGames};
use crate::commands::runner_downloads::remove_leftovers;
use crate::commands::stores::StoreInstalls;
use crate::env::Env;
use crate::error::AppError;
use crate::host_env::{host_command, host_std_command, is_flatpak, xdg_open};

const MANIFEST_URL: &str =
    "https://github.com/firsttris/laufzeit/releases/latest/download/latest.json";

/// The public half of the key the releases are signed with, as `tauri signer
/// generate` wrote it. Changing it cuts every installed Laufzeit off from
/// updates.
const PUBLIC_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDc4OERCNDFBQzIzRUM1N0QKUldSOXhUN0NHclNOZVBZbDNaa0Jtbk0xN2FPUDN6Q3FPYkhhVnZsVVR1bXZhT2lyZVJJNVd1VGoK";

const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);

#[derive(Deserialize)]
struct Manifest {
    version: String,
    #[serde(default)]
    platforms: BTreeMap<String, Package>,
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
struct Package {
    url: String,
    signature: String,
}

/// How this Laufzeit was installed, for the ways that can update themselves.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Installed {
    AppImage,
    Deb,
    Rpm,
}

impl Installed {
    /// The package's key in the manifest.
    fn platform(self) -> String {
        let kind = self.extension().to_lowercase();
        format!("linux-{}-{kind}", std::env::consts::ARCH)
    }

    fn extension(self) -> &'static str {
        match self {
            Installed::AppImage => "AppImage",
            Installed::Deb => "deb",
            Installed::Rpm => "rpm",
        }
    }
}

/// Whether the system comes as an image that packages aren't installed into
/// directly: Fedora's Atomic desktops, Bazzite.
fn is_image_based() -> bool {
    Path::new("/run/ostree-booted").exists()
}

/// `managed`: something else updates what's installed here, so packages can't.
fn installed_as(managed: bool, bundle: Option<BundleType>, env: Env) -> Option<Installed> {
    if managed && bundle != Some(BundleType::AppImage) {
        return None;
    }
    match bundle? {
        // Unpacked, there is no AppImage to replace.
        BundleType::AppImage => env("APPIMAGE")
            .is_some_and(|path| !path.is_empty())
            .then_some(Installed::AppImage),
        BundleType::Deb => Some(Installed::Deb),
        BundleType::Rpm => Some(Installed::Rpm),
        _ => None,
    }
}

fn installed_here() -> Option<Installed> {
    installed_as(
        is_flatpak() || is_image_based(),
        bundle_type(),
        &crate::env::process,
    )
}

#[derive(Serialize, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct AvailableUpdate {
    pub version: String,
    /// Whether Laufzeit can install it itself (see `install_update`).
    pub installable: bool,
}

#[derive(Serialize, Clone)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct UpdateProgress {
    /// The one being installed, which may be newer than the one that was found.
    version: String,
    #[cfg_attr(test, ts(type = "number"))]
    downloaded: u64,
    #[cfg_attr(test, ts(type = "number | null"))]
    total: Option<u64>,
}

fn parse_version(version: &str) -> Result<Version, String> {
    Version::parse(version.trim_start_matches('v'))
        .map_err(|e| format!("The update has an unreadable version ({version}): {e}"))
}

/// The update `manifest` holds for `current`; `None` when it isn't newer.
fn available(
    manifest: &Manifest,
    current: &Version,
    installed: Option<Installed>,
) -> Result<Option<AvailableUpdate>, String> {
    let version = parse_version(&manifest.version)?;
    if version <= *current {
        return Ok(None);
    }
    Ok(Some(AvailableUpdate {
        version: version.to_string(),
        installable: installed
            .is_some_and(|kind| manifest.platforms.contains_key(&kind.platform())),
    }))
}

async fn fetch_manifest(url: &str) -> Result<Manifest, AppError> {
    let unreachable = |error: reqwest::Error| AppError::UpdateCheckFailed {
        error: error.without_url().to_string(),
    };
    crate::http::client()
        .get(url)
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(unreachable)?
        .json()
        .await
        .map_err(unreachable)
}

/// The newer Laufzeit there is, if any.
#[tauri::command]
pub async fn check_for_update(app: AppHandle) -> Result<Option<AvailableUpdate>, AppError> {
    let manifest = fetch_manifest(MANIFEST_URL).await?;
    let installed = installed_here();
    Ok(available(
        &manifest,
        &app.package_info().version,
        installed,
    )?)
}

/// Opens what's new in `version`, which is also where its packages are.
#[tauri::command]
pub async fn open_update_page(version: String) -> Result<(), AppError> {
    let version = parse_version(&version)?;
    Ok(xdg_open(release_url(&version.to_string())).await?)
}

/// Checks that `file` was signed with `public_key` as the `kind` of package of
/// `version`.
fn verify(
    file: &Path,
    signature: &str,
    public_key: &str,
    kind: Installed,
    version: &Version,
) -> Result<(), String> {
    let text = |encoded: &str| {
        BASE64_STANDARD
            .decode(encoded.trim())
            .ok()
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .ok_or("it is unreadable")
    };
    let invalid = |e: minisign_verify::Error| e.to_string();
    let public_key = PublicKey::decode(&text(public_key)?).map_err(invalid)?;
    let signature = Signature::decode(&text(signature)?).map_err(invalid)?;
    let mut verifier = public_key.verify_stream(&signature).map_err(invalid)?;
    let mut file = fs::File::open(file).map_err(|e| e.to_string())?;
    let mut buffer = vec![0; 1 << 20];
    loop {
        match file.read(&mut buffer).map_err(|e| e.to_string())? {
            0 => break,
            read => verifier.update(&buffer[..read]),
        }
    }
    verifier.finalize().map_err(invalid)?;

    // The comment is covered by the signature, so it counts only now.
    let signed = |field: &str| {
        let mut fields = signature.trusted_comment().split('\t');
        fields.find_map(|text| text.strip_prefix(field))
    };
    let name = signed("file:").unwrap_or_default();
    if Path::new(name).extension() != Some(kind.extension().as_ref()) {
        return Err(format!("it was made for another package ({name})"));
    }
    match signed("version:").and_then(|signed| Version::parse(signed).ok()) {
        Some(signed) if signed == *version => Ok(()),
        Some(signed) => Err(format!("it was made for version {signed}, not {version}")),
        None => Err("it doesn't say for which version it was made".to_string()),
    }
}

/// A file or folder that's removed when it goes out of scope, however the
/// update ends.
struct Leftover(PathBuf);

impl Drop for Leftover {
    fn drop(&mut self) {
        let _ = if self.0.is_dir() {
            fs::remove_dir_all(&self.0)
        } else {
            fs::remove_file(&self.0)
        };
    }
}

async fn download(
    url: &str,
    version: &Version,
    target: &Path,
    mut on_progress: impl FnMut(UpdateProgress),
) -> Result<(), String> {
    let interrupted = |e: reqwest::Error| format!("Could not download the update: {e}");
    let unwritable = |e: std::io::Error| format!("Could not write {}: {e}", target.display());
    let response = crate::http::client()
        .get(url)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(interrupted)?;
    let total = response.content_length();
    let mut file = tokio::fs::File::create(target).await.map_err(unwritable)?;
    let mut downloaded = 0;
    let mut last: Option<Instant> = None;
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(interrupted)?;
        file.write_all(&chunk).await.map_err(unwritable)?;
        downloaded += chunk.len() as u64;
        if total == Some(downloaded) || last.is_none_or(|at| at.elapsed() >= PROGRESS_INTERVAL) {
            last = Some(Instant::now());
            on_progress(UpdateProgress {
                version: version.to_string(),
                downloaded,
                total,
            });
        }
    }
    // On the disk before it takes the old one's place.
    file.sync_all().await.map_err(unwritable)
}

/// Downloads `package` to `target` and checks its signature.
async fn fetch_package(
    package: &Package,
    kind: Installed,
    version: &Version,
    public_key: &'static str,
    target: &Path,
    on_progress: impl FnMut(UpdateProgress),
) -> Result<(), AppError> {
    download(&package.url, version, target, on_progress).await?;
    let (file, signature, version) = (
        target.to_path_buf(),
        package.signature.clone(),
        version.clone(),
    );
    tokio::task::spawn_blocking(move || verify(&file, &signature, public_key, kind, &version))
        .await
        .map_err(|e| format!("Checking the update failed: {e}"))?
        .map_err(|error| AppError::UpdateSignatureInvalid { error })
}

/// The name of the file or folder an update is downloaded to, which
/// `remove_leftovers` knows.
fn download_name() -> String {
    format!(".laufzeit-update-{}", uuid::Uuid::new_v4())
}

/// Removes updates whose download was cut off, e.g. by quitting Laufzeit.
pub fn remove_cut_off_updates(app: &AppHandle) {
    if let Ok(dir) = app.path().app_cache_dir() {
        remove_leftovers(&dir);
    }
    if installed_here() == Some(Installed::AppImage) {
        let appimage = own_executable_path(&crate::env::process)
            .ok()
            .and_then(|path| fs::canonicalize(path).ok());
        if let Some(dir) = appimage.as_deref().and_then(Path::parent) {
            remove_leftovers(dir);
        }
    }
}

/// Where the new AppImage is downloaded to: next to the old one, so that it
/// can take its place in one step. The link is followed first; replacing the
/// link itself would leave the old AppImage behind.
fn appimage_paths(appimage: &Path) -> Result<(PathBuf, PathBuf), AppError> {
    let current = fs::canonicalize(appimage)
        .map_err(|e| format!("Could not find {}: {e}", appimage.display()))?;
    let folder = current.parent().unwrap_or(Path::new("/"));
    let new = folder.join(download_name());
    match fs::File::create(&new) {
        Ok(_) => Ok((current, new)),
        Err(e) => Err(AppError::UpdateFolderNotWritable {
            path: folder.display().to_string(),
            error: e.to_string(),
        }),
    }
}

/// Puts the downloaded AppImage in the place of the current one. The running
/// Laufzeit keeps the old file until it quits.
fn replace_appimage(current: &Path, new: &Path) -> Result<(), String> {
    let failed = |e: std::io::Error| format!("Could not replace {}: {e}", current.display());
    let mode = fs::metadata(current).map_err(failed)?.permissions().mode();
    fs::set_permissions(new, fs::Permissions::from_mode(mode | 0o100)).map_err(failed)?;
    fs::rename(new, current).map_err(failed)
}

/// The command that installs the package at `path`, run through `pkexec`.
fn package_command(kind: Installed, path: &Path) -> Vec<String> {
    let path = path.display().to_string();
    let command: &[&str] = match kind {
        // Unlike dpkg, apt also installs what a new version depends on.
        Installed::Deb => &["apt-get", "install", "-y"],
        // RPM 6 refuses packages without RPM's own kind of signature. Ours was
        // checked already, see `verify`.
        _ => &["rpm", "-U", "--nosignature"],
    };
    command
        .iter()
        .map(|arg| arg.to_string())
        .chain([path])
        .collect()
}

/// What `pkexec` came back with. 126 is a dismissed password prompt, 127 one
/// that couldn't be shown or a wrong password.
fn package_result(code: Option<i32>, stderr: &str) -> Result<(), AppError> {
    match code {
        Some(0) => Ok(()),
        Some(126) => Err(AppError::UpdateNotAuthorized),
        _ => Err(AppError::UpdateInstallFailed {
            error: stderr.trim().to_string(),
        }),
    }
}

async fn install_package(kind: Installed, path: &Path) -> Result<(), AppError> {
    let output = host_command("pkexec")
        .args(package_command(kind, path))
        .output()
        .await
        .map_err(|e| AppError::UpdateInstallFailed {
            error: format!("pkexec: {e}"),
        })?;
    package_result(
        output.status.code(),
        &String::from_utf8_lossy(&output.stderr),
    )
}

static INSTALLING: AtomicBool = AtomicBool::new(false);

/// Ends the claim on `INSTALLING`, however the update ends.
struct Installing;

impl Installing {
    fn start() -> Result<Self, AppError> {
        match INSTALLING.swap(true, Ordering::SeqCst) {
            false => Ok(Installing),
            true => Err(AppError::UpdateRunning),
        }
    }
}

impl Drop for Installing {
    fn drop(&mut self) {
        INSTALLING.store(false, Ordering::SeqCst);
    }
}

/// Downloads, checks and installs the newest version, with `update-progress`
/// events; the version it installed. It runs after the next start (see
/// `restart_after_update`).
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<String, AppError> {
    let _installing = Installing::start()?;
    let kind = installed_here().ok_or(AppError::UpdateNotInstallable)?;
    let manifest = fetch_manifest(MANIFEST_URL).await?;
    let version = parse_version(&manifest.version)?;
    if version <= app.package_info().version {
        return Err(AppError::UpdateNotInstallable);
    }
    let package = manifest
        .platforms
        .get(&kind.platform())
        .ok_or(AppError::UpdateNotInstallable)?;
    let on_progress = |progress: UpdateProgress| {
        let _ = app.emit("update-progress", progress);
    };

    if kind == Installed::AppImage {
        let (current, new) = appimage_paths(&own_executable_path(&crate::env::process)?)?;
        let new = Leftover(new);
        fetch_package(package, kind, &version, PUBLIC_KEY, &new.0, on_progress).await?;
        replace_appimage(&current, &new.0)?;
        return Ok(version.to_string());
    }

    // Only the user can write there, so what was checked is what's installed.
    let folder = app
        .path()
        .app_cache_dir()
        .map_err(|e| format!("Could not resolve cache directory: {e}"))?
        .join(download_name());
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&folder)
        .map_err(|e| format!("Could not create {}: {e}", folder.display()))?;
    let folder = Leftover(folder);
    let file = folder.0.join(format!("laufzeit.{}", kind.extension()));
    fetch_package(package, kind, &version, PUBLIC_KEY, &file, on_progress).await?;
    install_package(kind, &file).await?;
    Ok(version.to_string())
}

/// Waits for the process `$1` to end, then becomes the program `$2`: the new
/// Laufzeit must not find the old one still running, or it would hand over to
/// it and quit. Gives up waiting after 15 seconds.
const RESTART_SCRIPT: &str = r#"i=0
while kill -0 "$1" 2>/dev/null && [ "$i" -lt 150 ]; do sleep 0.1; i=$((i+1)); done
exec "$2""#;

fn restart_command(program: &Path, pid: u32) -> std::process::Command {
    use std::os::unix::process::CommandExt;
    let mut command = host_std_command("sh");
    command
        .args(["-c", RESTART_SCRIPT, "sh", &pid.to_string()])
        .arg(program)
        .process_group(0);
    command
}

/// The program that is the new version now.
fn restart_program(kind: Installed, env: Env) -> Result<PathBuf, String> {
    if kind == Installed::AppImage {
        return own_executable_path(env);
    }
    // Not APPIMAGE, which can be of the AppImage Laufzeit was started from.
    let program = std::env::current_exe()
        .map_err(|e| format!("Could not resolve own executable path: {e}"))?;
    // After a package's update the running program's own file is gone.
    Ok(PathBuf::from(
        program.to_string_lossy().trim_end_matches(" (deleted)"),
    ))
}

/// Quits and starts the new version; not while a game or a store install
/// runs, which quitting would end.
#[tauri::command]
pub fn restart_after_update(app: AppHandle) -> Result<(), AppError> {
    let kind = installed_here().ok_or(AppError::UpdateNotInstallable)?;
    let busy = app.state::<LaunchingGames>().ids().len() + app.state::<StoreInstalls>().count();
    if busy > 0 {
        return Err(AppError::UpdateRestartWaits);
    }
    let program = restart_program(kind, &crate::env::process)?;
    restart_command(&program, std::process::id())
        .spawn()
        .map_err(|e| format!("Could not restart: {e}"))?;
    app.exit(0);
    Ok(())
}

#[cfg(test)]
mod tests;
