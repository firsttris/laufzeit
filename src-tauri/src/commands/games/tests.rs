use super::desktop_entry::*;
use super::launch_env::*;
use super::launch_steps::*;
use super::launching::*;
use super::library_entries::*;
use super::prefix_setup::*;
use super::processes::*;
use super::shortcuts::*;
use super::stop::*;
use super::wine_prefix::*;
use super::*;
use crate::commands::runners::runner_command;
use crate::test_util::TestDir;
use std::os::unix::fs::PermissionsExt;
use std::time::{Duration, Instant};

fn temp_path(name: &str) -> TestDir {
    TestDir::new(name)
}

fn set_executable(path: &Path) {
    let mut perms = fs::metadata(path).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(path, perms).unwrap();
}

fn write_prefix_arch(prefix_dir: &Path, arch: &str) {
    fs::write(
        prefix_dir.join("system.reg"),
        format!("WINE REGISTRY Version 2\n;; All keys relative to \\\\Machine\n\n#arch={arch}\n\n"),
    )
    .unwrap();
}

#[test]
fn normalizes_umu_fields_together() {
    assert_eq!(
        umu_fields(Some(" 12345 ".to_string()), Some(" GOG ".to_string())),
        (Some("umu-12345".to_string()), Some("gog".to_string()))
    );
    assert_eq!(umu_fields(None, Some("steam".to_string())), (None, None));
    assert_eq!(
        umu_fields(Some("".to_string()), Some("none".to_string())),
        (None, None)
    );
}

#[test]
fn command_on_path_uses_current_path_entries() {
    let temp_dir = temp_path("path-check");
    let command = temp_dir.join("gamemoderun");
    fs::write(&command, b"#!/bin/sh\n").unwrap();
    set_executable(&command);
    let path = temp_dir.to_str().unwrap();
    let env = crate::env::fake(&[("PATH", path)]);

    assert!(command_on_path_in("gamemoderun", &env));
    assert!(!command_on_path_in("definitely-missing", &env));
}
#[test]
fn launch_lock_dir_prefers_xdg_runtime_dir() {
    let env = crate::env::fake(&[("XDG_RUNTIME_DIR", "/run/user/1000")]);
    assert_eq!(
        launch_lock_dir(&env),
        PathBuf::from("/run/user/1000/laufzeit")
    );

    // SAFETY: getuid(2) can't fail and has no preconditions.
    let uid = unsafe { libc::getuid() };
    let fallback = std::env::temp_dir().join(format!("laufzeit-{uid}"));
    assert_eq!(launch_lock_dir(&crate::env::fake(&[])), fallback);
}
#[test]
fn sanitizes_shortcut_filenames() {
    assert_eq!(
        sanitize_filename("Baldur's Gate 3: Deluxe/Edition"),
        "Baldur_s Gate 3_ Deluxe_Edition"
    );
    assert_eq!(sanitize_filename(""), "game");
    assert_eq!(sanitize_filename("  \t\n  "), "__");
    assert_eq!(
        sanitize_filename("Already_Good-Name 2"),
        "Already_Good-Name 2"
    );
}

#[test]
fn desktop_directory_prefers_user_dirs_config() {
    let home = temp_path("home-desktop-dir");
    fs::create_dir_all(home.join(".config")).unwrap();
    fs::write(
        home.join(".config/user-dirs.dirs"),
        "XDG_DESKTOP_DIR=\"$HOME/Schreibtisch\"\n",
    )
    .unwrap();
    let env = crate::env::fake(&[("HOME", home.to_str().unwrap())]);

    assert_eq!(desktop_directory(&env).unwrap(), home.join("Schreibtisch"));
}
#[test]
fn desktop_directory_falls_back_to_home_desktop() {
    let home = temp_path("home-desktop-fallback");
    let env = crate::env::fake(&[("HOME", home.to_str().unwrap())]);

    assert_eq!(desktop_directory(&env).unwrap(), home.join("Desktop"));
    assert!(desktop_directory(&crate::env::fake(&[])).is_err());
}
#[test]
fn steer_profile_to_steamuser_creates_missing_user_symlink() {
    let prefix = temp_path("steamuser-link");
    let users_dir = prefix.join("drive_c/users");
    fs::create_dir_all(&users_dir).unwrap();

    steer_profiles_to_steamuser(&prefix, &["tristan".into(), "steamuser".into()]).unwrap();

    let steamuser_dir = users_dir.join("steamuser");
    let user_dir = users_dir.join("tristan");
    assert!(steamuser_dir.is_dir());
    assert_eq!(
        fs::read_link(&user_dir).unwrap(),
        PathBuf::from("steamuser")
    );
}

#[test]
fn steer_profile_to_steamuser_links_every_candidate_name() {
    let prefix = temp_path("steamuser-names");
    let users_dir = prefix.join("drive_c/users");

    steer_profiles_to_steamuser(&prefix, &["tristan".into(), "builder".into()]).unwrap();

    for name in ["tristan", "builder"] {
        assert_eq!(
            fs::read_link(users_dir.join(name)).unwrap(),
            PathBuf::from("steamuser")
        );
    }
}

#[test]
fn steer_profile_to_steamuser_keeps_existing_user_dir() {
    let prefix = temp_path("steamuser-existing");
    let user_dir = prefix.join("drive_c/users/tristan");
    fs::create_dir_all(&user_dir).unwrap();

    steer_profiles_to_steamuser(&prefix, &["tristan".into()]).unwrap();

    assert!(fs::symlink_metadata(&user_dir)
        .unwrap()
        .file_type()
        .is_dir());
}

#[test]
fn account_name_is_found() {
    assert!(account_name().is_some_and(|name| !name.is_empty()));
}

#[test]
fn applications_directory_prefers_xdg_data_home() {
    let env = crate::env::fake(&[("HOME", "/home/u"), ("XDG_DATA_HOME", "/data")]);
    assert_eq!(
        applications_directory(&env).unwrap(),
        PathBuf::from("/data/applications")
    );
}
#[test]
fn applications_directory_falls_back_to_local_share() {
    let env = crate::env::fake(&[("HOME", "/home/u")]);
    assert_eq!(
        applications_directory(&env).unwrap(),
        PathBuf::from("/home/u/.local/share/applications")
    );
}
#[test]
fn applications_directory_in_a_flatpak_is_the_hosts() {
    let env = crate::env::fake(&[
        ("FLATPAK_ID", "io.github.firsttris.Laufzeit"),
        ("HOME", "/home/u"),
        (
            "XDG_DATA_HOME",
            "/home/u/.var/app/io.github.firsttris.Laufzeit/data",
        ),
    ]);
    assert_eq!(
        applications_directory(&env).unwrap(),
        PathBuf::from("/home/u/.local/share/applications")
    );
}
#[test]
fn own_executable_path_prefers_appimage_env() {
    let env = crate::env::fake(&[("APPIMAGE", "/opt/Laufzeit.AppImage")]);
    assert_eq!(
        own_executable_path(&env).unwrap(),
        PathBuf::from("/opt/Laufzeit.AppImage")
    );
    assert_eq!(
        own_executable_path(&crate::env::fake(&[])).unwrap(),
        std::env::current_exe().unwrap()
    );
}
#[test]
fn another_programs_appimage_isnt_laufzeits() {
    let env = crate::env::fake(&[
        ("APPIMAGE", "/a/Some.AppImage"),
        ("APPDIR", "/tmp/.mount_SomeX"),
    ]);
    let own = |exe: &str| own_appimage(&env, Path::new(exe));
    assert_eq!(own("/usr/bin/laufzeit"), None);
    assert_eq!(
        own("/tmp/.mount_SomeX/usr/bin/laufzeit"),
        Some(PathBuf::from("/a/Some.AppImage"))
    );
}
#[test]
fn what_serves_the_whole_prefix_isnt_one_games() {
    for shared in [
        "/runners/wine/bin/wineserver\0",
        "C:\\windows\\system32\\services.exe\0",
        "C:\\windows\\system32\\winedevice.exe\0",
        "C:\\windows\\system32\\explorer.exe\0/desktop\0",
        "explorer.exe\0/desktop\0",
    ] {
        assert!(serves_the_prefix(shared.as_bytes()), "{shared}");
    }
    for own in [
        "C:\\Games\\Quake\\quake.exe\0",
        "C:\\Games\\Quake\\services.exe\0",
        "/bin/sh\0/runners/wine/bin/wine\0quake.exe\0",
        "",
    ] {
        assert!(!serves_the_prefix(own.as_bytes()), "{own}");
    }
}
#[test]
fn log_stdio_appends_stdout_and_stderr_to_the_same_file() {
    let log_dir = temp_path("log-stdio");
    let log_path = log_dir.join("game.log");
    fs::write(&log_path, b"existing\n").unwrap();

    let (stdout, stderr) = log_stdio(&log_path).unwrap();
    let status = std::process::Command::new("/bin/sh")
        .args(["-c", "printf 'out\\n'; printf 'err\\n' >&2"])
        .stdout(stdout)
        .stderr(stderr)
        .status()
        .unwrap();

    assert!(status.success());
    assert_eq!(
        fs::read_to_string(&log_path).unwrap(),
        "existing\nout\nerr\n"
    );
}

#[test]
fn relink_if_needed_replaces_wrong_links_and_ignores_missing_sources() {
    let dir = temp_path("relink");
    let src_a = dir.join("src-a.dll");
    let src_b = dir.join("src-b.dll");
    let dst = dir.join("dst.dll");
    fs::write(&src_a, b"a").unwrap();
    fs::write(&src_b, b"b").unwrap();
    std::os::unix::fs::symlink(&src_a, &dst).unwrap();

    relink_if_needed(&src_b, &dst).unwrap();
    assert_eq!(
        fs::canonicalize(&dst).unwrap(),
        fs::canonicalize(&src_b).unwrap()
    );

    let missing = dir.join("missing.dll");
    relink_if_needed(&missing, &dst).unwrap();
    assert_eq!(
        fs::canonicalize(&dst).unwrap(),
        fs::canonicalize(&src_b).unwrap()
    );
}

#[test]
fn syncs_directx_layers_into_a_64_bit_prefix() {
    let cache_dir = temp_path("dx-cache");
    let prefix_dir = temp_path("dx-prefix");
    let system32 = prefix_dir.join("drive_c/windows/system32");
    let syswow64 = prefix_dir.join("drive_c/windows/syswow64");
    fs::create_dir_all(&system32).unwrap();
    fs::create_dir_all(&syswow64).unwrap();
    write_prefix_arch(&prefix_dir, "win64");

    let dxvk64 = cache_dir.join("dxvk/x64");
    let dxvk32 = cache_dir.join("dxvk/x32");
    let vkd3d64 = cache_dir.join("vkd3d-proton/x64");
    let vkd3d32 = cache_dir.join("vkd3d-proton/x86");
    for dir in [&dxvk64, &dxvk32, &vkd3d64, &vkd3d32] {
        fs::create_dir_all(dir).unwrap();
    }

    fs::write(dxvk64.join("d3d11.dll"), b"64").unwrap();
    fs::write(dxvk32.join("d3d11.dll"), b"32").unwrap();
    fs::write(vkd3d64.join("d3d12.dll"), b"64").unwrap();
    fs::write(vkd3d32.join("d3d12.dll"), b"32").unwrap();

    let overrides = sync_directx_overrides_from_cache(&cache_dir, &prefix_dir).unwrap();

    assert_eq!(
        fs::canonicalize(system32.join("d3d11.dll")).unwrap(),
        fs::canonicalize(dxvk64.join("d3d11.dll")).unwrap()
    );
    assert_eq!(
        fs::canonicalize(syswow64.join("d3d11.dll")).unwrap(),
        fs::canonicalize(dxvk32.join("d3d11.dll")).unwrap()
    );
    assert_eq!(
        fs::canonicalize(system32.join("d3d12.dll")).unwrap(),
        fs::canonicalize(vkd3d64.join("d3d12.dll")).unwrap()
    );
    assert_eq!(
        fs::canonicalize(syswow64.join("d3d12.dll")).unwrap(),
        fs::canonicalize(vkd3d32.join("d3d12.dll")).unwrap()
    );
    assert_eq!(
        overrides,
        "d3d8,d3d9,d3d10core,d3d11,dxgi,d3d12,d3d12core=n,b"
    );
}

#[test]
fn syncs_directx_layers_into_a_32_bit_prefix() {
    let cache_dir = temp_path("dx-cache-win32");
    let prefix_dir = temp_path("dx-prefix-win32");
    let system32 = prefix_dir.join("drive_c/windows/system32");
    fs::create_dir_all(&system32).unwrap();
    write_prefix_arch(&prefix_dir, "win32");

    let dxvk32 = cache_dir.join("dxvk/x32");
    fs::create_dir_all(&dxvk32).unwrap();
    fs::write(dxvk32.join("dxgi.dll"), b"32").unwrap();

    sync_directx_overrides_from_cache(&cache_dir, &prefix_dir).unwrap();

    assert_eq!(
        fs::canonicalize(system32.join("dxgi.dll")).unwrap(),
        fs::canonicalize(dxvk32.join("dxgi.dll")).unwrap()
    );
    assert!(!prefix_dir
        .join("drive_c/windows/syswow64/dxgi.dll")
        .exists());
}

#[test]
fn game_env_merges_list_variables() {
    let mut env = vec![
        (
            "WINEDLLOVERRIDES".to_string(),
            "winemenubuilder.exe=;d3d11=n".to_string(),
        ),
        ("LD_PRELOAD".to_string(), "libgamemodeauto.so.0".to_string()),
        ("DXVK_HUD".to_string(), "0".to_string()),
    ];
    let game_vars = HashMap::from([
        ("WINEDLLOVERRIDES".to_string(), "dinput8=n,b".to_string()),
        ("LD_PRELOAD".to_string(), "libfoo.so".to_string()),
        ("DXVK_HUD".to_string(), "fps".to_string()),
    ]);
    add_game_env(&mut env, &game_vars);

    let get = |key: &str| {
        env.iter()
            .rev()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    };
    assert_eq!(
        get("WINEDLLOVERRIDES"),
        Some("winemenubuilder.exe=;d3d11=n;dinput8=n,b")
    );
    assert_eq!(get("LD_PRELOAD"), Some("libgamemodeauto.so.0:libfoo.so"));
    assert_eq!(get("DXVK_HUD"), Some("fps"));
}

#[test]
fn inherited_preload_is_kept() {
    let overlay = "/steam/ubuntu12_64/gameoverlayrenderer.so".to_string();
    let mut env = vec![("LD_PRELOAD".to_string(), "libgamemodeauto.so.0".to_string())];
    keep_inherited_preload(&mut env, Some(overlay.clone()));
    assert_eq!(env[0].1, format!("libgamemodeauto.so.0:{overlay}"));

    let mut env = vec![("DXVK_HUD".to_string(), "fps".to_string())];
    keep_inherited_preload(&mut env, Some(overlay.clone()));
    assert_eq!(env, vec![("DXVK_HUD".to_string(), "fps".to_string())]);

    let mut env = vec![
        ("LD_PRELOAD".to_string(), "libgamemodeauto.so.0".to_string()),
        ("LD_PRELOAD".to_string(), String::new()),
    ];
    keep_inherited_preload(&mut env, Some(overlay));
    assert_eq!(env[1].1, "");

    let mut env = vec![("LD_PRELOAD".to_string(), "libgamemodeauto.so.0".to_string())];
    keep_inherited_preload(&mut env, Some("   ".to_string()));
    assert_eq!(env[0].1, "libgamemodeauto.so.0");
}

#[test]
fn env_pairs_borrow_existing_entries_in_order() {
    let env = vec![
        ("A".to_string(), "1".to_string()),
        ("B".to_string(), "2".to_string()),
    ];

    assert_eq!(env_pairs(&env), vec![("A", "1"), ("B", "2")]);
}

#[test]
fn finds_a_games_shortcuts_by_their_launch_argument() {
    let dir = TestDir::new("dir");
    fs::create_dir_all(&dir).unwrap();
    let (id, other) = (Uuid::new_v4(), Uuid::new_v4());
    let entry = |id: Uuid| format!("[Desktop Entry]\nName=X\nExec=\"/a/laufzeit\" --launch {id}\n");
    fs::write(dir.join("X.desktop"), entry(id)).unwrap();
    fs::write(dir.join("X-12345678.desktop"), entry(other)).unwrap();
    fs::write(dir.join("notes.txt"), entry(id)).unwrap();

    assert_eq!(game_shortcuts(&dir, id), vec![dir.join("X.desktop")]);
}

#[test]
fn desktop_entries_are_escaped() {
    assert_eq!(desktop_string("Game: Part\\2\n"), "Game: Part\\\\2 ");
    assert_eq!(
        desktop_exec_arg(Path::new("/Apps/100% \"Pre$fixr\"/a\\b.AppImage")),
        r#""/Apps/100%% \\"Pre\\$fixr\\"/a\\\\b.AppImage""#
    );
    assert_eq!(
        desktop_exec_arg(Path::new("/opt/laufzeit")),
        "\"/opt/laufzeit\""
    );
}

#[test]
fn detects_32_bit_prefixes() {
    let dir = TestDir::new("dir");
    fs::create_dir_all(&dir).unwrap();
    assert!(!is_win32_prefix(&dir));
    let header = |arch: &str| {
        format!("WINE REGISTRY Version 2\n;; All keys relative to \\\\Machine\n\n#arch={arch}\n\n")
    };
    fs::write(dir.join("system.reg"), header("win64")).unwrap();
    assert!(!is_win32_prefix(&dir));
    fs::write(dir.join("system.reg"), header("win32")).unwrap();
    assert!(is_win32_prefix(&dir));
}

fn claim_eventually(launching: &LaunchingGames, id: Uuid) -> Option<LaunchGuard<'_>> {
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        if let Some(guard) = launching.claim(id) {
            return Some(guard);
        }
        if Instant::now() > deadline {
            return None;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn launching_games_refuses_a_launch_in_another_process() {
    let (here, elsewhere) = (LaunchingGames::default(), LaunchingGames::default());
    let id = Uuid::new_v4();
    let elsewhere_guard = elsewhere.claim(id).unwrap();
    if let Some(here_guard) = here.claim(id) {
        assert!(here.ids().contains(&id));
        drop(here_guard);
    } else {
        assert!(here.ids().is_empty());
    }
    drop(elsewhere_guard);
    assert!(claim_eventually(&here, id).is_some());
}

#[test]
fn launching_games_refuses_a_second_launch() {
    let launching = LaunchingGames::default();
    let id = Uuid::new_v4();
    let guard = launching.claim(id).unwrap();
    assert!(launching.claim(id).is_none());
    drop(guard);
    assert!(claim_eventually(&launching, id).is_some());
}

#[test]
fn launching_games_ids_track_claim_lifecycle() {
    let launching = LaunchingGames::default();
    let first = Uuid::new_v4();
    let second = Uuid::new_v4();

    let first_guard = launching.claim(first).unwrap();
    let second_guard = launching.claim(second).unwrap();

    let ids = launching.ids();
    assert!(ids.contains(&first));
    assert!(ids.contains(&second));
    assert_eq!(ids.len(), 2);

    drop(first_guard);
    let ids = launching.ids();
    assert!(!ids.contains(&first));
    assert!(ids.contains(&second));
    assert_eq!(ids.len(), 1);

    drop(second_guard);
    assert!(launching.ids().is_empty());
}

#[test]
fn process_running_rejects_missing_pids() {
    assert!(!process_running(u32::MAX));
}

#[test]
fn pkill_pattern_matches_paths_literally() {
    assert_eq!(
        pkill_pattern("/drive_c/Program Files (x86)/Game [v1.2]/game+.exe"),
        r"[/]drive_c/Program Files \(x86\)/Game \[v1\.2\]/game\+\.exe"
    );
    assert_eq!(pkill_pattern("umu-run /g.exe"), r"[u]mu-run /g\.exe");
    assert_eq!(pkill_pattern("^x"), r"\^x");
}

#[test]
fn pkill_pattern_matches_the_process_but_not_itself() {
    if !command_on_path("sleep") || !command_on_path("pgrep") {
        return;
    }

    let fraction = format!("0.{}", Uuid::new_v4().as_u128() % 1_000_000_000);
    let target = format!("sleep 30 {fraction}");
    let mut child = std::process::Command::new("sleep")
        .args(["30", &fraction])
        .spawn()
        .unwrap();
    let pattern = pkill_pattern(&target);

    let found = std::process::Command::new("pgrep")
        .args(["-f", &pattern])
        .output()
        .unwrap();
    let pids = String::from_utf8_lossy(&found.stdout);
    assert_eq!(pids.trim(), child.id().to_string());
    assert!(!regex_self_match(&pattern));

    child.kill().unwrap();
    child.wait().unwrap();
}

fn regex_self_match(pattern: &str) -> bool {
    if !command_on_path("grep") {
        return false;
    }

    use std::io::Write;
    let mut grep = std::process::Command::new("grep")
        .args(["-qE", pattern])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    grep.stdin
        .take()
        .unwrap()
        .write_all(pattern.as_bytes())
        .unwrap();
    grep.wait().unwrap().success()
}

#[test]
fn process_tree_helpers_see_real_processes() {
    if !command_on_path("sh") {
        return;
    }

    let mut child = std::process::Command::new("sh")
        .args(["-c", "sleep 30 & wait"])
        .spawn()
        .unwrap();
    let pid = child.id();
    std::thread::sleep(Duration::from_millis(200));

    assert!(process_running(pid));
    let descendants = process_descendants(pid);
    assert_eq!(descendants.len(), 1);

    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap()
        .block_on(kill_process_tree(pid));
    child.wait().unwrap();

    assert!(!process_running(pid));
    let deadline = Instant::now() + Duration::from_secs(2);
    while process_running(descendants[0]) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!process_running(descendants[0]));
}

#[test]
fn any_unit_active_reads_systemctl_is_active_output() {
    assert!(!any_unit_active("inactive\ninactive\nunknown\n"));
    assert!(any_unit_active("inactive\nactive\ninactive\n"));
    assert!(!any_unit_active("activating\nfailed\n"));
    assert!(!any_unit_active(""));
}

#[test]
fn a_game_starts_in_its_exes_folder() {
    let dir = crate::test_util::TestDir::new("working-dir");
    let exe = dir.join("Game.exe");
    fs::write(&exe, "").unwrap();
    assert_eq!(working_dir(&exe), Some(&*dir));
    assert_eq!(working_dir(&dir.join("gone/Game.exe")), None);
    assert_eq!(working_dir(Path::new("Game.exe")), None);
}

#[test]
fn finds_a_store_games_install_folder_from_its_exe() {
    let dir = crate::test_util::TestDir::new("store-install");
    let exe = dir.join("Binaries/Win64/Game.exe");
    fs::create_dir_all(exe.parent().unwrap()).unwrap();
    fs::write(&exe, "").unwrap();
    fs::create_dir_all(dir.join("Redist")).unwrap();
    fs::write(dir.join("Redist/setup.exe"), "").unwrap();
    assert_eq!(
        store_install_dir(&exe, "Redist/setup.exe").as_deref(),
        Some(dir.as_ref())
    );
    assert_eq!(store_install_dir(&exe, "Missing/setup.exe"), None);
}

/// A fake `/proc` entry for `marked_processes_in`.
fn fake_process(proc_dir: &Path, pid: u32, environ: &[&str], state: char) {
    let dir = proc_dir.join(pid.to_string());
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("environ"), environ.join("\0") + "\0").unwrap();
    fs::write(
        dir.join("stat"),
        format!("{pid} (wine (stub)) {state} 1 1 1"),
    )
    .unwrap();
}

#[test]
fn marked_processes_are_found_by_their_environment() {
    let proc_dir = temp_path("marked-processes");
    let id = Uuid::parse_str("248930e7-2809-4558-adb4-21bc7bb85fd6").unwrap();
    let other = Uuid::parse_str("db98268d-118a-4a13-85ef-8d5d222e3b6d").unwrap();
    let marker = format!("{GAME_ID_VAR}={id}");
    fake_process(&proc_dir, 10, &["HOME=/home/u", &marker], 'S');
    fake_process(&proc_dir, 11, &[&marker, "WINEPREFIX=/p"], 'R');
    // Exited, not reaped yet.
    fake_process(&proc_dir, 12, &[&marker], 'Z');
    // Another game, and the marker's name only as part of a value.
    fake_process(&proc_dir, 13, &[&format!("{GAME_ID_VAR}={other}")], 'S');
    fake_process(&proc_dir, 14, &[&format!("NOTE={marker}")], 'S');
    // Not a process.
    fs::create_dir_all(proc_dir.join("self")).unwrap();

    let mut pids = marked_processes_in(&proc_dir, id);
    pids.sort();
    assert_eq!(pids, vec![10, 11]);
    assert!(marked_processes_in(&proc_dir.join("missing"), id).is_empty());
    let mut all = all_marked_processes_in(&proc_dir);
    all.sort_by_key(|(_, pid)| *pid);
    assert_eq!(all, vec![(id, 10), (id, 11), (other, 13)]);
}

/// Review of #51: with a hung wineserver and a game that ignores SIGTERM,
/// a stop takes all of `GRACEFUL_STOP_MAX`, and the CLI must not give up
/// (and report the game as running elsewhere) before the window is done.
#[test]
fn handed_over_stop_waits_longer_than_the_longest_stop() {
    assert_eq!(GRACEFUL_STOP_MAX, Duration::from_secs(25));
    assert!(HANDED_OVER_STOP_WAIT > GRACEFUL_STOP_MAX);
}

#[test]
fn shortcuts_start_the_flatpak_through_flatpak_run() {
    let env = crate::env::fake(&[
        ("FLATPAK_ID", "io.github.firsttris.Laufzeit"),
        ("HOME", "/home/u"),
    ]);
    let launch = own_launch(&env).unwrap();
    assert_eq!(
        desktop_exec_prefix(&launch),
        "\"flatpak\" \"run\" \"io.github.firsttris.Laufzeit\""
    );
    assert_eq!(launch.start_dir, PathBuf::from("/home/u"));
}

#[test]
fn shortcuts_start_the_appimage_by_its_path_as_before() {
    let env = crate::env::fake(&[("APPIMAGE", "/opt/Laufzeit.AppImage")]);
    let launch = own_launch(&env).unwrap();
    assert_eq!(desktop_exec_prefix(&launch), "\"/opt/Laufzeit.AppImage\"");
    assert_eq!(launch.start_dir, PathBuf::from("/opt"));
}

fn run_with_time<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap()
        .block_on(future)
}

#[test]
fn a_step_that_never_answers_stops_holding_the_launch_after_its_limit() {
    // Like a D-Bus or GTK call that never gets a reply: it only returns once
    // the test lets it, long after the limit.
    let (release, blocked) = std::sync::mpsc::channel::<()>();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    let started = Instant::now();
    let result = runtime.block_on(within_time_limit(Duration::from_millis(200), move || {
        let _ = blocked.recv();
        "switched"
    }));
    assert_eq!(result, None);
    assert!(started.elapsed() < Duration::from_secs(2));
    // Dropping a runtime waits for its blocking threads: let this one end.
    drop(release);
}

#[test]
fn a_step_that_answers_in_time_gives_its_result() {
    let result = run_with_time(within_time_limit(Duration::from_secs(5), || "switched"));
    assert_eq!(result, Some("switched"));
}

#[test]
fn a_step_that_panics_gives_nothing_instead_of_failing_the_launch() {
    let result: Option<()> = run_with_time(within_time_limit(Duration::from_secs(5), || {
        panic!("no display")
    }));
    assert_eq!(result, None);
}

#[test]
fn a_dxvk_frame_rate_also_reaches_dxvk_3() {
    let pair = |key: &str, value: &str| (key.to_string(), value.to_string());
    let mut env = vec![pair("DXVK_FRAME_RATE", "58")];
    keep_dxvk_frame_rate(&mut env, None);
    assert_eq!(
        env,
        [
            pair("DXVK_FRAME_RATE", "58"),
            pair("DXVK_CONFIG", "dxvk.maxFrameRate = 58"),
        ]
    );

    // What the game's own config says comes later and wins.
    let mut env = vec![
        pair("DXVK_CONFIG", "d3d9.maxFrameRate = 30"),
        pair("DXVK_FRAME_RATE", "58"),
    ];
    keep_dxvk_frame_rate(&mut env, None);
    assert_eq!(
        env.last().unwrap().1,
        "dxvk.maxFrameRate = 58;d3d9.maxFrameRate = 30"
    );

    let mut env = vec![pair("DXVK_FRAME_RATE", "fast")];
    keep_dxvk_frame_rate(&mut env, None);
    assert_eq!(env.len(), 1);
}

#[test]
fn mako_gets_only_layer_switches_its_launcher_accepts() {
    let pair = |key: &str, value: &str| (key.to_string(), value.to_string());
    let none = |_: &str| None;
    let on = [pair("ENABLE_VKBASALT", "1")];
    assert_eq!(
        mako_layer_switches(&on, &[], &none),
        (
            vec![pair("MANGOHUD", "0"), pair("ENABLE_VKBASALT", "1")],
            false
        )
    );
    // MangoHud from the desktop session, with a value MAKO doesn't know.
    let session = |name: &str| (name == "MANGOHUD").then(|| "dlsym".to_string());
    assert_eq!(
        mako_layer_switches(&on, &[], &session),
        (
            vec![pair("MANGOHUD", "1"), pair("ENABLE_VKBASALT", "0")],
            true
        )
    );
    // What's set for the game alone wins over the rest.
    assert_eq!(
        mako_layer_switches(&on, &[pair("MANGOHUD", "0")], &session),
        (
            vec![pair("MANGOHUD", "0"), pair("ENABLE_VKBASALT", "1")],
            false
        )
    );
}

#[test]
fn a_dll_the_picked_version_lacks_leaves_no_dangling_link() {
    let dir = TestDir::new("dangling-dll");
    fs::create_dir_all(dir.join("")).unwrap();
    let (src, dst) = (dir.join("src.dll"), dir.join("dst.dll"));
    fs::write(&src, "dll").unwrap();
    relink_if_needed(&src, &dst).unwrap();
    assert!(dst.exists());
    fs::remove_file(&src).unwrap();
    relink_if_needed(&src, &dst).unwrap();
    assert!(!dst.is_symlink());

    // A file of Wine's own stays.
    fs::write(&dst, "builtin").unwrap();
    relink_if_needed(&src, &dst).unwrap();
    assert!(dst.exists());
}

/// A game gets Laufzeit's own environment under the variables set for it, so
/// a `DXVK_CONFIG` from the desktop session mustn't be replaced by the frame
/// limit alone.
#[test]
fn the_frame_limit_keeps_the_sessions_dxvk_config() {
    let pair = |key: &str, value: &str| (key.to_string(), value.to_string());
    let session = || Some("dxgi.syncInterval = 0".to_string());
    let mut env = vec![pair("DXVK_FRAME_RATE", "58")];
    keep_dxvk_frame_rate(&mut env, session());
    assert_eq!(
        env.last().unwrap(),
        &pair(
            "DXVK_CONFIG",
            "dxvk.maxFrameRate = 58;dxgi.syncInterval = 0"
        )
    );

    // One the game explicitly sets to nothing still clears it.
    let mut env = vec![pair("DXVK_CONFIG", ""), pair("DXVK_FRAME_RATE", "58")];
    keep_dxvk_frame_rate(&mut env, session());
    assert_eq!(
        env.last().unwrap(),
        &pair("DXVK_CONFIG", "dxvk.maxFrameRate = 58")
    );
}

#[test]
fn a_browser_the_game_opened_is_not_part_of_it() {
    let proc_dir = temp_path("marked-browser");
    let id = Uuid::new_v4();
    let marker = format!("{GAME_ID_VAR}={id}");
    for (pid, exe) in [
        (10, "/opt/wine/bin/wine64-preloader"),
        (11, "/usr/lib/firefox/firefox"),
        (12, "/opt/google/chrome/chrome"),
        (13, "/usr/lib/chromium/chrome_crashpad_handler"),
        (14, "/usr/bin/zenity"),
    ] {
        fake_process(&proc_dir, pid, &[&marker], 'S');
        std::os::unix::fs::symlink(exe, proc_dir.join(pid.to_string()).join("exe")).unwrap();
    }
    let mut pids = marked_processes_in(&proc_dir, id);
    pids.sort();
    fs::remove_dir_all(&proc_dir).unwrap();
    assert_eq!(pids, [10, 14]);
}

#[test]
fn tells_a_games_programs_from_wines_own() {
    for line in [
        "C:\\Games\\Fallout 4\\Fallout4.exe\0-windowed\0",
        "Z:\\home\\u\\Games\\x\\Game.EXE\0",
        "/opt/wine/bin/wine\0/home/u/Games/game.exe\0",
        "game.exe\0",
        // Named like one of Wine's, but in the game's own folder.
        "C:\\Games\\x\\Start.exe\0",
    ] {
        assert!(is_games_program(line.as_bytes()), "{line:?}");
    }
    for line in [
        "C:\\windows\\system32\\services.exe\0",
        "C:\\windows\\system32\\explorer.exe\0/desktop\0",
        "explorer.exe\0",
        "/opt/wine/bin/wineserver\0",
        "C:\\Games\\x\\UnityCrashHandler64.exe\0--attach\0",
        "C:\\Games\\x\\crashpad_handler.exe\0",
        "start.exe\0/unix\0/home/u/Games/game.exe\0",
        "/usr/bin/firefox\0https://example.com\0",
        "",
    ] {
        assert!(!is_games_program(line.as_bytes()), "{line:?}");
    }
}

#[test]
fn a_launch_can_be_cancelled_before_anyone_waits() {
    tauri::async_runtime::block_on(async {
        let launching = LaunchingGames::default();
        let id = Uuid::new_v4();
        assert!(!launching.cancel(id));
        let guard = launching.claim(id).unwrap();
        assert!(launching.cancel(id));
        tokio::time::timeout(Duration::from_secs(1), guard.launch.cancelled.notified())
            .await
            .unwrap();
    });
}

#[test]
fn what_a_launch_runs_is_marked_as_the_games() {
    tauri::async_runtime::block_on(async {
        let id = Uuid::new_v4();
        let print = || async {
            let mut command = runner_command(Path::new("sh"), [("OTHER", "1")]);
            command.args(["-c", &format!("echo \"${GAME_ID_VAR}/$OTHER\"")]);
            String::from_utf8(command.output().await.unwrap().stdout).unwrap()
        };
        assert_eq!(LAUNCH.scope(id, print()).await, format!("{id}/1\n"));
        assert_eq!(print().await, "/1\n");
    });
}

#[test]
fn a_prefix_without_a_registry_is_only_half_set_up() {
    let prefix = temp_path("half-prefix");
    fs::create_dir_all(prefix.join("drive_c/windows")).unwrap();
    assert!(!prefix_is_set_up(&prefix));
    fs::write(prefix.join("system.reg"), "WINE REGISTRY Version 2\n").unwrap();
    assert!(prefix_is_set_up(&prefix));
    fs::write(prefix.join(SETUP_MARKER), "").unwrap();
    assert!(!prefix_is_set_up(&prefix));
    fs::remove_dir_all(&prefix).unwrap();
}

#[test]
fn a_prefix_of_another_wine_is_outdated() {
    use std::os::unix::fs::MetadataExt;
    let root = temp_path("outdated-prefix");
    let (prefix, runner) = (root.join("prefix"), root.join("runner"));
    fs::create_dir_all(&prefix).unwrap();
    fs::create_dir_all(runner.join("share/wine")).unwrap();
    // A runner without the file: nothing to compare with.
    assert!(!outdated_for(&prefix, &runner));
    let inf = runner.join("share/wine/wine.inf");
    fs::write(&inf, "").unwrap();
    assert!(outdated_for(&prefix, &runner));
    let stamp = prefix.join(".update-timestamp");
    let mtime = fs::metadata(&inf).unwrap().mtime();
    fs::write(&stamp, format!("{mtime}\n")).unwrap();
    assert!(!outdated_for(&prefix, &runner));
    fs::write(&stamp, (mtime - 1).to_string()).unwrap();
    assert!(outdated_for(&prefix, &runner));
    fs::write(&stamp, "disable\n").unwrap();
    assert!(!outdated_for(&prefix, &runner));
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn wine_mono_stays_out_of_a_prefix_with_microsofts_dotnet() {
    let prefix = temp_path("mono-prefix");
    fs::create_dir_all(&prefix).unwrap();
    let log = prefix.join("winetricks.log");
    assert!(wants_wine_mono(&prefix, false));
    // .NET (Core) doesn't replace the Framework, which is what Mono is for.
    fs::write(
        &log,
        "dotnetcoredesktop3\ndotnet8\ndotnet10\ndotnetdesktop9\n",
    )
    .unwrap();
    assert!(wants_wine_mono(&prefix, false));
    fs::create_dir_all(prefix.join("drive_c/windows/mono")).unwrap();
    assert!(!wants_wine_mono(&prefix, false));
    assert!(wants_wine_mono(&prefix, true));
    fs::write(&log, "corefonts\ndotnet48\n").unwrap();
    assert!(!wants_wine_mono(&prefix, true));
    fs::remove_dir_all(&prefix).unwrap();
}

#[test]
fn a_prefix_is_set_up_by_one_at_a_time() {
    tauri::async_runtime::block_on(async {
        let lock = prefix_setup_lock(Path::new("/p/one"));
        let _held = lock.lock().await;
        assert!(prefix_setup_lock(Path::new("/p/one")).try_lock().is_err());
        assert!(prefix_setup_lock(Path::new("/p/two")).try_lock().is_ok());
    });
}

/// A runner whose `wine` treats a prefix like the real one (seen with Wine
/// 10.0): it notes `wine.inf`'s time before it sets anything up and does
/// nothing once that's there, unless forced with `-u`; and a prefix with a
/// registry but without its DLLs doesn't start at all.
fn fake_wine(root: &Path) -> (PathBuf, PathBuf) {
    use std::os::unix::fs::MetadataExt;
    let runner = root.join("runner");
    fs::create_dir_all(runner.join("share/wine")).unwrap();
    let inf = runner.join("share/wine/wine.inf");
    fs::write(&inf, "").unwrap();
    let mtime = fs::metadata(&inf).unwrap().mtime();
    let wine = runner.join("wine");
    let script = format!(
        r#"#!/bin/sh
cd "$WINEPREFIX" || exit 1
dll=drive_c/windows/system32/kernel32.dll
[ -e system.reg ] && [ ! -e $dll ] && exit 53
if [ "$2" = -u ] || [ "$(cat .update-timestamp)" != {mtime} ]; then
    echo {mtime} > .update-timestamp
    mkdir -p drive_c/windows/system32 drive_c/windows/syswow64
    echo >> setups
    touch $dll drive_c/windows/syswow64/kernel32.dll
fi
echo "set up" >> system.reg
"#
    );
    fs::write(&wine, script).unwrap();
    set_executable(&wine);
    (runner, wine)
}

fn set_up(root: &Path, runner: &Path, wine: &Path) -> Result<bool, String> {
    let log = root.join("log.txt");
    fs::write(&log, "").unwrap();
    let prefix = root.join("prefix");
    tauri::async_runtime::block_on(set_up_wine_prefix(wine, runner, &prefix, &log, &|| {}))
}

#[test]
fn a_setup_that_was_cut_off_is_begun_anew() {
    use std::os::unix::fs::MetadataExt;
    // As a cancelled wineboot leaves the prefix: before and after the first
    // DLLs, with the registry its wineserver saved on the way out.
    for dll in [false, true] {
        let root = temp_path("cut-off-setup");
        let (runner, wine) = fake_wine(&root);
        let prefix = root.join("prefix");
        let system32 = prefix.join("drive_c/windows/system32");
        fs::create_dir_all(&system32).unwrap();
        if dll {
            fs::write(system32.join("kernel32.dll"), "").unwrap();
        }
        let mtime = fs::metadata(runner.join("share/wine/wine.inf")).unwrap();
        let stamp = format!("{}\n", mtime.mtime());
        fs::write(prefix.join(".update-timestamp"), stamp).unwrap();
        fs::write(prefix.join("system.reg"), "half\n").unwrap();
        fs::write(prefix.join(SETUP_MARKER), "").unwrap();

        assert_eq!(set_up(&root, &runner, &wine), Ok(false));
        assert!(prefix
            .join("drive_c/windows/syswow64/kernel32.dll")
            .exists());
        let registry = fs::read_to_string(prefix.join("system.reg")).unwrap();
        assert_eq!(registry, "set up\n");
        assert!(prefix_is_set_up(&prefix));
    }
}

#[test]
fn an_update_that_was_cut_off_is_done_again_and_keeps_the_registry() {
    let root = temp_path("cut-off-update");
    let (runner, wine) = fake_wine(&root);
    let prefix = root.join("prefix");
    fs::create_dir_all(&prefix).unwrap();
    assert_eq!(set_up(&root, &runner, &wine), Ok(false));
    fs::write(prefix.join("system.reg"), "the user's\n").unwrap();
    // Another Wine, whose update dies after noting its time.
    fs::write(prefix.join(".update-timestamp"), "1\n").unwrap();
    let dying = root.join("dying-wine");
    let script = "#!/bin/sh\ncp \"$WINEPREFIX/.laufzeit-setup\" \"$WINEPREFIX/../marker\"\n";
    fs::write(&dying, script).unwrap();
    set_executable(&dying);
    assert_eq!(set_up(&root, &runner, &dying), Ok(true));
    fs::copy(root.join("marker"), prefix.join(SETUP_MARKER)).unwrap();
    use std::os::unix::fs::MetadataExt;
    let inf = fs::metadata(runner.join("share/wine/wine.inf")).unwrap();
    fs::write(prefix.join(".update-timestamp"), inf.mtime().to_string()).unwrap();
    let wow64 = prefix.join("drive_c/windows/syswow64/kernel32.dll");
    fs::remove_file(&wow64).unwrap();

    assert_eq!(set_up(&root, &runner, &wine), Ok(true));
    assert!(wow64.exists());
    let registry = fs::read_to_string(prefix.join("system.reg")).unwrap();
    assert_eq!(registry, "the user's\nset up\n");
    assert!(prefix_is_set_up(&prefix));
}

#[test]
fn a_registry_wine_has_yet_to_save_is_no_reason_to_set_up_again() {
    let root = temp_path("unsaved-registry");
    let (runner, wine) = fake_wine(&root);
    let prefix = root.join("prefix");
    fs::create_dir_all(&prefix).unwrap();
    assert_eq!(set_up(&root, &runner, &wine), Ok(false));
    // As while the first game still runs in the new prefix.
    fs::remove_file(prefix.join("system.reg")).unwrap();
    assert_eq!(set_up(&root, &runner, &wine), Ok(false));
    assert_eq!(fs::read_to_string(prefix.join("setups")).unwrap(), "\n");
}

#[test]
fn a_setup_waits_for_another_laufzeits() {
    let root = temp_path("other-setup");
    let (runner, wine) = fake_wine(&root);
    let prefix = root.join("prefix");
    fs::create_dir_all(&prefix).unwrap();
    let log = root.join("log.txt");
    fs::write(&log, "").unwrap();
    let marker = prefix.join(SETUP_MARKER);
    let other = fs::File::create(&marker).unwrap();
    other.lock().unwrap();
    tauri::async_runtime::block_on(async {
        let setup = set_up_wine_prefix(&wine, &runner, &prefix, &log, &|| {});
        tokio::pin!(setup);
        let waited = tokio::time::timeout(Duration::from_secs(1), &mut setup).await;
        assert!(waited.is_err());
        assert!(!prefix.join("setups").exists());
        // It dies: this one takes over.
        drop(other);
        assert_eq!(setup.await, Ok(false));
    });
    assert!(prefix_is_set_up(&prefix));
}

#[test]
fn proton_sets_up_a_prefix_wine_was_cut_off_in() {
    let root = temp_path("cut-off-then-proton");
    let prefix = root.join("prefix");
    fs::create_dir_all(prefix.join("drive_c")).unwrap();
    fs::write(prefix.join("system.reg"), "half\n").unwrap();
    fs::write(prefix.join(SETUP_MARKER), "").unwrap();
    let log = root.join("log.txt");
    fs::write(&log, "").unwrap();
    let mut umu = tokio::process::Command::new("sh");
    umu.args(["-c", "echo proton >> \"$0/system.reg\"; exit 1"]);
    umu.arg(&prefix);
    tauri::async_runtime::block_on(create_proton_prefix(umu, &prefix, &log)).unwrap();
    assert!(prefix_is_set_up(&prefix));
    let registry = fs::read_to_string(prefix.join("system.reg")).unwrap();
    assert_eq!(registry, "proton\n");
}

/// A launch still preparing `prefix`, with a process that takes `trap` on
/// SIGTERM, as `prepare_prefix` holds it.
async fn preparing(prefix: &Path, trap: &str) {
    let lock = prefix_setup_lock(prefix);
    let _held = lock.lock().await;
    let script = format!("trap '{trap}' TERM; while :; do sleep 0.1; done");
    let mut setup = runner_command(Path::new("sh"), []);
    let _ = setup.args(["-c", &script]).status().await;
}

async fn until_marked(id: Uuid) {
    while marked_processes(id).is_empty() {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    // For `sh` to get to its trap.
    tokio::time::sleep(Duration::from_millis(300)).await;
}

#[test]
fn a_cancelled_setup_has_ended_before_the_next_one_begins() {
    tauri::async_runtime::block_on(async {
        let (running, launching) = (RunningGames::default(), LaunchingGames::default());
        let id = Uuid::new_v4();
        let guard = launching.claim(id).unwrap();
        let prefix = PathBuf::from(format!("/p/{id}"));
        let next = async {
            until_marked(id).await;
            launching.cancel(id);
            let _held = prefix_setup_lock(&prefix).lock_owned().await;
            marked_processes(id)
        };
        let launch = run_unless_cancelled(&running, &guard, preparing(&prefix, "sleep 1; exit"));
        let (result, left) = tokio::join!(launch, next);
        assert!(result.is_none());
        assert_eq!(left, Vec::<u32>::new());
    });
}

#[test]
fn quitting_waits_for_a_setup_that_ignores_sigterm() {
    tauri::async_runtime::block_on(async {
        let (running, launching) = (RunningGames::default(), LaunchingGames::default());
        let id = Uuid::new_v4();
        let prefix = PathBuf::from(format!("/p/{id}"));
        let launch = async {
            let guard = launching.claim(id).unwrap();
            run_unless_cancelled(&running, &guard, preparing(&prefix, "")).await
        };
        let quit = async {
            until_marked(id).await;
            end_games(&running, &launching).await;
            marked_processes(id)
        };
        let (_, left) = tokio::join!(launch, quit);
        assert_eq!(left, Vec::<u32>::new());
    });
}

#[test]
fn a_launch_of_this_process_holds_the_games_lock_too() {
    let launching = LaunchingGames::default();
    let id = Uuid::new_v4();
    let guard = launching.claim(id).unwrap();
    assert!(launch_locked_elsewhere(id));
    drop(guard);
    assert!(!launch_locked_elsewhere(id));
}

#[test]
fn protons_wayland_driver_gets_laufzeits_monitor() {
    let pair = |name: &str, value: &str| (name.to_string(), value.to_string());
    let monitor = |mut env: Vec<(String, String)>| {
        set_wayland_monitor(&mut env, "DP-2", &|_| None);
        env.into_iter()
            .rfind(|(name, _)| name == "PROTON_WAYLAND_MONITOR")
            .map(|(_, value)| value)
    };
    let wayland = pair("PROTON_ENABLE_WAYLAND", "1");
    assert_eq!(monitor(vec![wayland.clone()]).as_deref(), Some("DP-2"));
    assert_eq!(monitor(vec![pair("PROTON_ENABLE_WAYLAND", "0")]), None);
    assert_eq!(monitor(vec![]), None);
    let own = pair("PROTON_WAYLAND_MONITOR", "HDMI-A-1");
    assert_eq!(monitor(vec![wayland, own]).as_deref(), Some("HDMI-A-1"));
}

/// What Laufzeit was started with reaches the game too, unless the launch
/// sets it itself.
#[test]
fn a_monitor_named_in_laufzeits_own_environment_stays() {
    let named = |name: &str| (name == "PROTON_WAYLAND_MONITOR").then(|| "HDMI-A-1".to_string());
    let wayland = [("PROTON_ENABLE_WAYLAND".to_string(), "1".to_string())];
    let mut env = wayland.to_vec();
    set_wayland_monitor(&mut env, "DP-2", &named);
    assert_eq!(env, wayland);
}

/// The driver can be switched on there as well, for all games.
#[test]
fn the_wayland_driver_may_be_on_in_laufzeits_own_environment() {
    let on = |name: &str| (name == "PROTON_ENABLE_WAYLAND").then(|| "1".to_string());
    let mut env = Vec::new();
    set_wayland_monitor(&mut env, "DP-2", &on);
    let monitor = ("PROTON_WAYLAND_MONITOR".to_string(), "DP-2".to_string());
    assert_eq!(env, [monitor]);
    // Off for this game.
    let off = [("PROTON_ENABLE_WAYLAND".to_string(), "0".to_string())];
    let mut env = off.to_vec();
    set_wayland_monitor(&mut env, "DP-2", &on);
    assert_eq!(env, off);
}
