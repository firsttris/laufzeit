use super::*;

#[test]
fn the_loop_device_is_read_from_udisksctl() {
    assert_eq!(
        parse_loop_device("Mapped file /home/me/Games/Disc 1.iso as /dev/loop3."),
        Some("/dev/loop3".to_string())
    );
    assert_eq!(parse_loop_device("Error setting up loop device"), None);
}

#[test]
fn the_mount_point_is_read_from_the_mount_table() {
    let mounts = "/dev/nvme0n1p2 / btrfs rw 0 0\n\
                  /dev/loop3 /run/media/me/HALF\\040LIFE\\0402 iso9660 ro,nosuid 0 0\n\
                  /dev/loop31 /mnt/other iso9660 ro 0 0\n";
    assert_eq!(
        mount_point_of(mounts, "/dev/loop3"),
        Some(PathBuf::from("/run/media/me/HALF LIFE 2"))
    );
    assert_eq!(mount_point_of(mounts, "/dev/loop4"), None);
}

#[test]
fn autorun_inf_names_the_program_without_its_arguments() {
    assert_eq!(
        autorun_program("[autorun]\r\nopen=Setup.exe /autorun\r\nicon=game.ico\r\n"),
        Some("Setup.exe".to_string())
    );
    assert_eq!(
        autorun_program("[AutoRun]\n; menu\nOPEN = \"Install\\Game Setup.exe\" -x\n"),
        Some("Install/Game Setup.exe".to_string())
    );
    assert_eq!(
        autorun_program("[autorun]\nshellexecute=.\\autorun.exe\n"),
        Some("autorun.exe".to_string())
    );
    assert_eq!(
        autorun_program("[other]\nopen=wrong.exe\n[autorun]\nlabel=Disc\n"),
        None
    );
}

#[test]
fn a_discs_installer_is_found_in_any_case() {
    let disc = tempfile::tempdir().unwrap();
    fs::write(disc.path().join("SETUP.EXE"), "").unwrap();
    assert_eq!(
        disc_installer(disc.path(), None).unwrap(),
        disc.path().join("SETUP.EXE")
    );

    fs::create_dir(disc.path().join("INSTALL")).unwrap();
    fs::write(disc.path().join("INSTALL/GAMESETUP.EXE"), "").unwrap();
    fs::write(
        disc.path().join("AUTORUN.INF"),
        "[autorun]\nopen=install\\gamesetup.exe\n",
    )
    .unwrap();
    assert_eq!(
        disc_installer(disc.path(), None).unwrap(),
        disc.path().join("INSTALL/GAMESETUP.EXE")
    );

    assert_eq!(
        disc_installer(disc.path(), Some(Path::new("setup.exe"))).unwrap(),
        disc.path().join("SETUP.EXE")
    );
    assert!(disc_installer(disc.path(), Some(Path::new("missing.exe"))).is_err());
}

#[test]
fn a_disc_without_an_installer_lists_its_programs() {
    let disc = tempfile::tempdir().unwrap();
    fs::write(disc.path().join("Launcher.exe"), "").unwrap();
    let error = disc_installer(disc.path(), None).unwrap_err();
    assert!(error.contains("Launcher.exe"), "{error}");
}

#[test]
fn only_iso_files_are_disc_images() {
    assert!(is_disc_image(Path::new("/g/Disc.ISO")));
    assert!(is_disc_image(Path::new("/g/disc.iso")));
    assert!(!is_disc_image(Path::new("/g/setup.exe")));
    assert!(!is_disc_image(Path::new("/g/iso")));
}
