use std::io::{Read, Write};
use std::os::unix::fs::{symlink, PermissionsExt};

use super::*;
use crate::test_util::TestDir;

/// A key made for these tests with `tauri signer generate`, and what
/// `tauri signer sign --app-version 9.9.9` made of `NEW`.
const KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDczN0Y4OEZBMUUzQzJDN0EKUldSNkxEd2Urb2gvYzVLNWgxVGZlMlYxVklXRjlXUFdZWlF2WndRYnk1L0xHTGdkQk1BR2s1ckUK";
const NEW: &[u8] = b"new laufzeit";
const SIGNATURE: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVSNkxEd2Urb2gvYzdXOUdvbnFpeGtxcUg4bTdSUVNVeTZnZUlGZmJFYm1oWlJDQVgxZ2t1b1NhK0Q2WXFEOUJHNmV4TmF4SFJPWTJFaUM0RW5PUzU5RDI3UzV3TitrTFFRPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk3OTI5OTkwCWZpbGU6bmV3LkFwcEltYWdlCXZlcnNpb246OS45LjkKU1p2QVpPTXg4Zi9XK28rSHh3YTZoU2lLR0pEd3ZSOHpRVGRWb3ViRmhOZnEvTDlEM2ViRFNVR0hEU1lWRWNHQnlUMTNHRk0wcGtIb1dFR1YxeWNuQlE9PQo=";

fn version(text: &str) -> Version {
    Version::parse(text).unwrap()
}

fn manifest(json: &str) -> Manifest {
    serde_json::from_str(json).unwrap()
}

/// Answers one request with `status` and `body`; the URL to ask.
fn serve(status: &'static str, body: &'static [u8]) -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/file", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let _ = stream.read(&mut [0; 4096]);
        let head = format!(
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        stream.write_all(head.as_bytes()).unwrap();
        stream.write_all(body).unwrap();
    });
    url
}

fn fetch(url: String, version: &str, target: &Path) -> Result<Vec<u64>, AppError> {
    fetch_as(Installed::AppImage, url, version, target)
}

fn fetch_as(
    kind: Installed,
    url: String,
    version: &str,
    target: &Path,
) -> Result<Vec<u64>, AppError> {
    let package = Package {
        url,
        signature: SIGNATURE.to_string(),
    };
    let mut seen = Vec::new();
    tauri::async_runtime::block_on(fetch_package(
        &package,
        kind,
        &self::version(version),
        KEY,
        target,
        |progress| seen.push(progress.downloaded),
    ))?;
    Ok(seen)
}

#[test]
fn the_built_in_public_key_is_readable() {
    let text = String::from_utf8(BASE64_STANDARD.decode(PUBLIC_KEY).unwrap()).unwrap();
    assert!(PublicKey::decode(&text).is_ok());
}

#[test]
fn only_a_newer_version_is_an_update() {
    let offered = |offered: &str, current: &str| {
        let manifest = manifest(&format!(r#"{{"version":"{offered}"}}"#));
        available(&manifest, &version(current), None)
            .unwrap()
            .map(|update| update.version)
    };
    assert_eq!(offered("0.3.0", "0.2.9").as_deref(), Some("0.3.0"));
    assert_eq!(offered("v0.2.10", "0.2.9").as_deref(), Some("0.2.10"));
    assert_eq!(offered("0.2.9", "0.2.9"), None);
    assert_eq!(offered("0.2.8", "0.2.9"), None);
    assert!(available(&manifest(r#"{"version":"new"}"#), &version("0.2.9"), None).is_err());
}

#[test]
fn an_update_is_installable_when_the_release_has_this_kind_of_package() {
    let key = Installed::AppImage.platform();
    let manifest = manifest(&format!(
        r#"{{"version":"1.0.0","platforms":{{"{key}":{{"url":"u","signature":"s"}}}}}}"#
    ));
    let installable = |kind| {
        available(&manifest, &version("0.2.9"), kind)
            .unwrap()
            .unwrap()
            .installable
    };
    assert!(installable(Some(Installed::AppImage)));
    assert!(!installable(Some(Installed::Deb)));
    assert!(!installable(None));
}

#[test]
fn only_the_packages_that_can_replace_themselves_do() {
    let none = crate::env::fake(&[]);
    let appimage = crate::env::fake(&[("APPIMAGE", "/a/Laufzeit.AppImage")]);
    assert_eq!(
        installed_as(false, Some(BundleType::AppImage), &appimage),
        Some(Installed::AppImage)
    );
    assert_eq!(
        installed_as(false, Some(BundleType::Deb), &none),
        Some(Installed::Deb)
    );
    assert_eq!(
        installed_as(false, Some(BundleType::Rpm), &none),
        Some(Installed::Rpm)
    );
    assert_eq!(installed_as(false, None, &none), None);
    // The Flatpak is built from a .deb's files, and an image-based system
    // takes no .rpm; an AppImage is the user's own file there, too.
    assert_eq!(installed_as(true, Some(BundleType::Deb), &none), None);
    assert_eq!(installed_as(true, Some(BundleType::Rpm), &none), None);
    assert_eq!(
        installed_as(true, Some(BundleType::AppImage), &appimage),
        Some(Installed::AppImage)
    );
}

#[test]
fn an_unpacked_appimage_does_not_update_itself() {
    // Without APPIMAGE its own path is a program inside the unpacked folder,
    // which the new AppImage would overwrite.
    for env in [&[][..], &[("APPIMAGE", "")]] {
        let env = crate::env::fake(env);
        assert_eq!(installed_as(false, Some(BundleType::AppImage), &env), None);
    }
}

#[test]
fn a_signed_download_is_accepted_with_its_progress() {
    let dir = TestDir::new("update-ok");
    let target = dir.join("new");
    let seen = fetch(serve("200 OK", NEW), "9.9.9", &target).unwrap();
    assert_eq!(fs::read(&target).unwrap(), NEW);
    assert_eq!(seen.last(), Some(&(NEW.len() as u64)));
}

#[test]
fn the_progress_names_the_version_being_downloaded() {
    let dir = TestDir::new("update-progress-version");
    let mut seen = Vec::new();
    tauri::async_runtime::block_on(download(
        &serve("200 OK", NEW),
        &version("9.9.9"),
        &dir.join("new"),
        |progress| seen.push(progress.version),
    ))
    .unwrap();
    assert_eq!(seen.last().map(String::as_str), Some("9.9.9"));
}

#[test]
fn a_changed_download_is_refused() {
    let dir = TestDir::new("update-changed");
    let result = fetch(serve("200 OK", b"bad laufzeit"), "9.9.9", &dir.join("new"));
    assert!(matches!(
        result,
        Err(AppError::UpdateSignatureInvalid { .. })
    ));
}

#[test]
fn an_old_release_offered_as_a_newer_one_is_refused() {
    let dir = TestDir::new("update-relabelled");
    let result = fetch(serve("200 OK", NEW), "10.0.0", &dir.join("new"));
    let Err(AppError::UpdateSignatureInvalid { error }) = result else {
        panic!("accepted");
    };
    assert!(error.contains("9.9.9"), "{error}");
}

#[test]
fn another_kind_of_package_is_refused() {
    let dir = TestDir::new("update-kind");
    let result = fetch_as(
        Installed::Deb,
        serve("200 OK", NEW),
        "9.9.9",
        &dir.join("new"),
    );
    assert!(matches!(
        result,
        Err(AppError::UpdateSignatureInvalid { .. })
    ));
}

#[test]
fn a_signature_of_another_key_is_refused() {
    let dir = TestDir::new("update-key");
    let file = dir.join("new");
    fs::write(&file, NEW).unwrap();
    assert!(verify(
        &file,
        SIGNATURE,
        KEY,
        Installed::AppImage,
        &version("9.9.9")
    )
    .is_ok());
    assert!(verify(
        &file,
        SIGNATURE,
        PUBLIC_KEY,
        Installed::AppImage,
        &version("9.9.9")
    )
    .is_err());
    assert!(verify(
        &file,
        "not base64!",
        KEY,
        Installed::AppImage,
        &version("9.9.9")
    )
    .is_err());
}

#[test]
fn a_missing_download_or_manifest_is_an_error() {
    let dir = TestDir::new("update-404");
    assert!(fetch(serve("404 Not Found", b"no"), "9.9.9", &dir.join("new")).is_err());
    let manifest = tauri::async_runtime::block_on(fetch_manifest(&serve("404 Not Found", b"no")));
    assert!(matches!(manifest, Err(AppError::UpdateCheckFailed { .. })));
}

#[test]
fn the_new_appimage_takes_the_old_ones_place() {
    let dir = TestDir::new("update-appimage");
    let (real, link) = (dir.join("Laufzeit.AppImage"), dir.join("link"));
    fs::write(&real, "old").unwrap();
    fs::set_permissions(&real, fs::Permissions::from_mode(0o755)).unwrap();
    symlink(&real, &link).unwrap();

    let (current, new) = appimage_paths(&link).unwrap();
    fs::write(&new, "new").unwrap();
    replace_appimage(&current, &new).unwrap();

    assert_eq!(fs::read_to_string(&real).unwrap(), "new");
    assert_eq!(
        fs::metadata(&real).unwrap().permissions().mode() & 0o777,
        0o755
    );
    assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
    assert!(!new.exists());
}

#[test]
fn a_failed_update_leaves_the_appimage_alone_and_nothing_behind() {
    let dir = TestDir::new("update-failed");
    let appimage = dir.join("Laufzeit.AppImage");
    fs::write(&appimage, "old").unwrap();
    {
        let (_, new) = appimage_paths(&appimage).unwrap();
        let new = Leftover(new);
        assert!(fetch(serve("200 OK", b"bad laufzeit"), "9.9.9", &new.0).is_err());
    }
    assert_eq!(fs::read_to_string(&appimage).unwrap(), "old");
    assert_eq!(fs::read_dir(&*dir).unwrap().count(), 1);
}

#[test]
fn a_download_that_was_cut_off_is_removed_later() {
    // Quitting in the middle of it: nothing ran to clean up.
    let dir = TestDir::new("update-cut-off");
    let appimage = dir.join("Laufzeit.AppImage");
    fs::write(&appimage, "old").unwrap();
    let (_, new) = appimage_paths(&appimage).unwrap();
    let days_ago = std::time::SystemTime::now() - Duration::from_secs(48 * 60 * 60);
    for file in [&appimage, &new] {
        fs::File::open(file)
            .unwrap()
            .set_modified(days_ago)
            .unwrap();
    }
    remove_leftovers(&dir.join(""));
    assert!(!new.exists());
    assert!(appimage.exists());
}

#[test]
fn packages_go_to_the_package_manager() {
    let path = Path::new("/c/laufzeit.deb");
    assert_eq!(
        package_command(Installed::Deb, path),
        ["apt-get", "install", "-y", "/c/laufzeit.deb"]
    );
    assert_eq!(
        package_command(Installed::Rpm, path),
        ["rpm", "-U", "--nosignature", "/c/laufzeit.deb"]
    );
    assert!(package_result(Some(0), "").is_ok());
    assert!(matches!(
        package_result(Some(126), ""),
        Err(AppError::UpdateNotAuthorized)
    ));
    assert!(matches!(
        package_result(Some(100), " broken\n"),
        Err(AppError::UpdateInstallFailed { error }) if error == "broken"
    ));
}

#[test]
fn only_one_update_at_a_time() {
    let first = Installing::start().unwrap();
    assert!(matches!(Installing::start(), Err(AppError::UpdateRunning)));
    drop(first);
    assert!(Installing::start().is_ok());
}

#[test]
fn a_package_restarts_itself_and_not_the_appimage_it_was_started_from() {
    // E.g. from a terminal that is an AppImage and passes its APPIMAGE on.
    let env = crate::env::fake(&[("APPIMAGE", "/a/Terminal.AppImage")]);
    assert_eq!(
        restart_program(Installed::Deb, &env).unwrap(),
        std::env::current_exe().unwrap()
    );
    assert_eq!(
        restart_program(Installed::AppImage, &env).unwrap(),
        PathBuf::from("/a/Terminal.AppImage")
    );
}

#[test]
fn the_new_laufzeit_starts_once_the_old_one_is_gone() {
    let dir = TestDir::new("update-restart");
    let (program, started) = (dir.join("new laufzeit"), dir.join("started"));
    fs::write(
        &program,
        format!("#!/bin/sh\ntouch '{}'\n", started.display()),
    )
    .unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();

    let mut old = std::process::Command::new("sleep")
        .arg("60")
        .spawn()
        .unwrap();
    let mut restart = restart_command(&program, old.id()).spawn().unwrap();
    std::thread::sleep(Duration::from_millis(400));
    assert!(!started.exists());
    old.kill().unwrap();
    old.wait().unwrap();
    assert!(restart.wait().unwrap().success());
    assert!(started.exists());
}
