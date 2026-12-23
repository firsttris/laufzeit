use super::*;
use crate::test_util::TestDir;

#[test]
fn deleting_a_linked_runner_keeps_its_target() {
    // What `delete_runner` relies on for a runner linked in from
    // elsewhere: `remove_dir_all` doesn't follow the link.
    let dir = TestDir::new("dir");
    let target = dir.join("steam/GE-Proton11-7");
    fs::create_dir_all(&target).unwrap();
    fs::write(target.join("proton"), "").unwrap();
    let link = dir.join("runners/GE-Proton11-7");
    fs::create_dir_all(link.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&target, &link).unwrap();
    assert_eq!(scan_runners(link.parent().unwrap()).unwrap().len(), 1);

    fs::remove_dir_all(&link).unwrap();
    assert!(!link.exists());
    assert!(target.join("proton").is_file());
}

#[test]
fn a_32_bit_prefix_gets_the_32_bit_wine() {
    let dir = TestDir::new("win32");
    let runner = dir.join("wine-10");
    fs::create_dir_all(runner.join("bin")).unwrap();
    for name in ["wine", "wine64"] {
        fs::write(runner.join("bin").join(name), "").unwrap();
    }
    fs::create_dir_all(runner.join("lib/wine/x86_64-unix")).unwrap();
    assert!(wine_binary(&runner, false).unwrap().ends_with("wine64"));
    assert!(wine_binary(&runner, true).unwrap_err().contains("wine-10"));
    fs::create_dir_all(runner.join("lib/wine/i386-unix")).unwrap();
    assert!(wine_binary(&runner, true).unwrap().ends_with("wine"));
}

#[test]
fn a_family_is_the_name_without_its_version() {
    for (name, family) in [
        ("GE-Proton10-4", "GE-Proton"),
        ("proton-cachyos-10.0-20260102-slr", "proton-cachyos-slr"),
        (
            "proton-cachyos-10.0-20260102-slr-x86_64",
            "proton-cachyos-slr-x86_64",
        ),
        (
            "proton-cachyos-10.0-20260102-slr-x86_64_v3",
            "proton-cachyos-slr-x86_64_v3",
        ),
        ("cachyos-11.0-20261204-slr", "cachyos-slr"),
        ("wine-11.18-staging-amd64-wow64", "wine-staging-amd64-wow64"),
        // Kron4ek's builds are named by their tag.
        ("11.23", ""),
        ("12.0-rc2", ""),
    ] {
        assert_eq!(family_of(name), family);
    }
}

#[test]
fn the_newest_of_each_family_is_marked() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["GE-Proton9-27", "GE-Proton10-4", "proton-cachyos-9.0"] {
        std::fs::create_dir(dir.path().join(name)).unwrap();
        std::fs::write(dir.path().join(name).join("proton"), "").unwrap();
    }
    let latest: Vec<String> = scan_runners(dir.path())
        .unwrap()
        .into_iter()
        .filter(|r| r.latest)
        .map(|r| r.id)
        .collect();
    assert_eq!(latest, ["GE-Proton10-4", "proton-cachyos-9.0"]);
}

#[test]
fn a_release_is_newer_than_its_release_candidates() {
    let mut names = ["12.1", "12.0", "12.0-rc10", "11.23", "12.0-rc2"];
    names.sort_by(|a, b| version_cmp(a, b));
    assert_eq!(names, ["11.23", "12.0-rc2", "12.0-rc10", "12.0", "12.1"]);
}
