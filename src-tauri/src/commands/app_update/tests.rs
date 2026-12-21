use super::*;

#[test]
fn an_appimage_replaces_the_file_it_was_started_from() {
    let env = env::fake(&[("APPIMAGE", "/home/u/Applications/laufzeit.AppImage")]);
    assert_eq!(
        update_method(Some(BundleType::AppImage), &env),
        UpdateMethod::AppImage
    );
    // Not started from its file: the updater would overwrite the binary in
    // the mount, so it only says there's a new version.
    let env = env::fake(&[("APPIMAGE", "")]);
    assert_eq!(
        update_method(Some(BundleType::AppImage), &env),
        UpdateMethod::Manual
    );
}

#[test]
fn packages_install_and_the_rest_only_hear_of_the_update() {
    let none = env::fake(&[]);
    assert_eq!(
        update_method(Some(BundleType::Deb), &none),
        UpdateMethod::Package
    );
    assert_eq!(
        update_method(Some(BundleType::Rpm), &none),
        UpdateMethod::Package
    );
    // `tauri dev`, `cargo run`, the Flatpak's own build: no package type.
    assert_eq!(update_method(None, &none), UpdateMethod::Manual);
    let flatpak = env::fake(&[
        ("FLATPAK_ID", "io.github.firsttris.Laufzeit"),
        ("APPIMAGE", "/x.AppImage"),
    ]);
    assert_eq!(
        update_method(Some(BundleType::AppImage), &flatpak),
        UpdateMethod::Manual
    );
}
