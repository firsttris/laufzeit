use super::*;
use crate::env::fake;

const OLD: &[u8] = b"the old icon";
const NEW: &[u8] = b"the new icon";
/// SHA-256 of `OLD`.
const OLD_SHA256: &str = "0e27f949030831d688c1c87afa54844a6401279cebf1b38921f9ce64ae10c209";

struct Menu {
    root: tempfile::TempDir,
}

impl Menu {
    fn new() -> Self {
        Self {
            root: tempfile::tempdir().unwrap(),
        }
    }

    fn write(&self, path: &str, contents: impl AsRef<[u8]>) -> PathBuf {
        let path = self.root.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, contents).unwrap();
        path
    }

    fn entry(&self, path: &str, name: &str, icon: &str) {
        self.write(
            path,
            format!("[Desktop Entry]\nName={name}\nExec=/apps/{name}\nIcon={icon}\n"),
        );
    }

    fn refresh(&self) {
        self.refresh_with(&[(OLD_SHA256, NEW)]);
    }

    fn refresh_with(&self, replacements: &[Replacement]) {
        let home = self.root.path().join("home");
        refresh(
            &fake(&[("HOME", home.to_str().unwrap())]),
            &self.root.path().join("system"),
            replacements,
        );
    }
}

const ENTRY: &str = "home/.local/share/applications/laufzeit.desktop";

#[test]
fn replaces_the_old_icon_a_menu_entry_names_by_its_path() {
    let menu = Menu::new();
    let icon = menu.write("AppImages/.icons/laufzeit", OLD);
    menu.entry(ENTRY, "laufzeit", icon.to_str().unwrap());
    menu.refresh();
    assert_eq!(fs::read(&icon).unwrap(), NEW);
    assert_eq!(files_in(icon.parent().unwrap()), [icon]);
}

#[test]
fn replaces_the_old_icon_a_menu_entry_names_in_the_icon_theme() {
    let menu = Menu::new();
    let icon = menu.write(
        "home/.local/share/icons/hicolor/256x256/apps/appimagekit_1_laufzeit.png",
        OLD,
    );
    menu.entry(ENTRY, "laufzeit", "appimagekit_1_laufzeit");
    menu.refresh();
    assert_eq!(fs::read(icon).unwrap(), NEW);
}

#[test]
fn replaces_the_old_icon_of_an_entry_for_all_users() {
    let menu = Menu::new();
    let icon = menu.write("opt/laufzeit/icons/laufzeit", OLD);
    menu.entry(
        "system/applications/laufzeit-AM.desktop",
        "laufzeit",
        icon.to_str().unwrap(),
    );
    menu.refresh();
    assert_eq!(fs::read(icon).unwrap(), NEW);
}

#[test]
fn replaces_what_a_link_points_to() {
    let menu = Menu::new();
    let icon = menu.write("icons/real.png", OLD);
    let link = menu.root.path().join("icons/link.png");
    std::os::unix::fs::symlink(&icon, &link).unwrap();
    menu.entry(ENTRY, "laufzeit", link.to_str().unwrap());
    menu.refresh();
    assert_eq!(fs::read(&icon).unwrap(), NEW);
    assert!(link.is_symlink());
}

#[test]
fn keeps_an_icon_somebody_chose() {
    let menu = Menu::new();
    let icon = menu.write("icons/mine.png", "my own icon");
    menu.entry(ENTRY, "laufzeit", icon.to_str().unwrap());
    menu.refresh();
    assert_eq!(fs::read(icon).unwrap(), b"my own icon");
}

#[test]
fn leaves_other_programs_alone() {
    let menu = Menu::new();
    let icon = menu.write("icons/other.png", OLD);
    menu.entry(
        "home/.local/share/applications/other.desktop",
        "other",
        icon.to_str().unwrap(),
    );
    menu.refresh();
    assert_eq!(fs::read(icon).unwrap(), OLD);
}

#[test]
fn copes_with_entries_without_a_usable_icon() {
    let menu = Menu::new();
    for (index, icon) in ["", "missing", "../up", "/", "/nowhere.png"]
        .iter()
        .enumerate()
    {
        menu.entry(
            &format!("home/.local/share/applications/{index}.desktop"),
            "laufzeit",
            icon,
        );
    }
    menu.refresh();
}

#[test]
fn the_icons_of_today_are_not_old() {
    for (_, new) in REPLACEMENTS {
        let digest = hex::encode(Sha256::digest(new));
        assert!(REPLACEMENTS.iter().all(|(old, _)| *old != digest));
    }
}

#[test]
fn knows_every_icon_laufzeit_had_before() {
    for old in [
        &include_bytes!("fixtures/icon-0.2.5.png")[..],
        include_bytes!("fixtures/icon-0.2.9.png"),
    ] {
        let menu = Menu::new();
        let icon = menu.write("icons/laufzeit.png", old);
        menu.entry(ENTRY, "laufzeit", icon.to_str().unwrap());
        menu.refresh_with(REPLACEMENTS);
        assert_eq!(
            fs::read(icon).unwrap(),
            include_bytes!("../../../icons/32x32.png")
        );
    }
}
