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
