//! The whole way of a game through the real program: added, started, stopped.
//! Only Wine is a stand-in, a shell script that notes how it was called and
//! stays until its session is ended. Nothing leaves the test's own folders,
//! and nothing is downloaded.

use std::fs;
use std::io::Read;
use std::os::unix::fs::{lchown, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use serde_json::Value;

#[path = "play_a_game/stores.rs"]
mod stores;

/// Long enough for a loaded build server; everything here takes about a second.
const PATIENCE: Duration = Duration::from_secs(60);

/// `wineboot` sets the prefix up as far as Laufzeit looks at it. A game is
/// `crash.exe`, which exits with an error, or anything else, which runs on.
const WINE: &str = r#"#!/bin/sh
echo "$1" >> "$WINEPREFIX/calls"
case "$1" in
  wineboot)
    mkdir -p "$WINEPREFIX/drive_c/windows/system32" \
      "$WINEPREFIX/drive_c/windows/syswow64" "$WINEPREFIX/drive_c/windows/mono"
    echo '#arch=win64' > "$WINEPREFIX/system.reg" ;;
  *crash.exe)
    echo "the stand-in crashes"
    exit 3 ;;
  *)
    shift
    printf '%s\n' "$PWD" "$TEST_VARIABLE" "$WINEDLLOVERRIDES" "$@" > "$WINEPREFIX/game.tmp"
    echo $$ > "$WINEPREFIX/pid"
    echo $$ >> "$WINEPREFIX/pids"
    mv "$WINEPREFIX/game.tmp" "$WINEPREFIX/game"
    exec sleep 300 ;;
esac
"#;

/// `-k` ends everything in the prefix.
const WINESERVER: &str = r#"#!/bin/sh
echo "wineserver $*" >> "$WINEPREFIX/calls"
case "$1" in -k*) kill $(cat "$WINEPREFIX/pids") ;; esac
"#;

/// A home of its own, with a runner and what a first launch would download.
struct Home {
    dir: tempfile::TempDir,
}

/// Laufzeit refuses to run as root, which builds in a container often do.
const NOBODY: u32 = 65534;

fn is_root() -> bool {
    // SAFETY: only reads the process's own user ID.
    unsafe { libc::geteuid() == 0 }
}

/// What a running Laufzeit deletes meanwhile is fine to miss.
fn give_to_nobody(path: &Path) {
    if let Err(e) = lchown(path, Some(NOBODY), Some(NOBODY)) {
        assert_eq!(e.kind(), std::io::ErrorKind::NotFound, "{path:?}: {e}");
    }
    if path.is_dir() && !path.is_symlink() {
        for entry in fs::read_dir(path).into_iter().flatten().flatten() {
            give_to_nobody(&entry.path());
        }
    }
}

impl Home {
    fn new() -> Self {
        let dir = tempfile::Builder::new()
            .prefix("laufzeit-e2e-")
            .tempdir()
            .unwrap();
        let home = Home { dir };
        for (name, script) in [("wine", WINE), ("wineserver", WINESERVER)] {
            let path = home.data(&format!("runners/stand-in/bin/{name}"));
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, script).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        }
        for (layer, modules) in [
            ("dxvk/x64", "d3d8 d3d9 d3d10core d3d11 dxgi"),
            ("dxvk/x32", "d3d8 d3d9 d3d10core d3d11 dxgi"),
            ("vkd3d-proton/x64", "d3d12 d3d12core"),
            ("vkd3d-proton/x86", "d3d12 d3d12core"),
        ] {
            let layer = home.data(&format!("directx-layers/{layer}"));
            fs::create_dir_all(&layer).unwrap();
            for module in modules.split(' ') {
                fs::write(layer.join(format!("{module}.dll")), "").unwrap();
            }
        }
        for game in ["quake.exe", "crash.exe", "doom.exe"] {
            fs::create_dir_all(home.path("games")).unwrap();
            fs::write(home.path("games").join(game), "").unwrap();
        }
        fs::create_dir(home.path("run")).unwrap();
        fs::set_permissions(home.path("run"), fs::Permissions::from_mode(0o700)).unwrap();
        if is_root() {
            give_to_nobody(home.dir.path());
        }
        home
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn data(&self, name: &str) -> PathBuf {
        self.path("data/com.tristan.laufzeit").join(name)
    }

    /// Laufzeit's command line. Chromium wants a display even without a
    /// window: a virtual one where there is `xvfb-run`, else the session's.
    fn laufzeit(&self, args: &[&str]) -> Command {
        let program = env!("CARGO_BIN_EXE_laufzeit");
        let virtual_display = std::env::var_os("PATH")
            .is_some_and(|path| std::env::split_paths(&path).any(|d| d.join("xvfb-run").is_file()));
        let mut command = if virtual_display {
            let mut command = Command::new("xvfb-run");
            // It puts stderr into stdout, where the results are.
            let apart = r#"exec "$@" 2>> stderr"#;
            command.args(["-a", "sh", "-c", apart, "sh", program]);
            command
        } else {
            assert!(
                std::env::var_os("DISPLAY").is_some(),
                "This test needs xvfb-run (package xvfb) or an X display"
            );
            Command::new(program)
        };
        command
            .args(args)
            .env("HOME", self.path("home"))
            .env("XDG_DATA_HOME", self.path("data"))
            .env("XDG_CONFIG_HOME", self.path("config"))
            .env("XDG_CACHE_HOME", self.path("cache"))
            .env("XDG_STATE_HOME", self.path("state"))
            .env("XDG_RUNTIME_DIR", self.path("run"))
            .env("LANG", "C.UTF-8")
            .env_remove("LANGUAGE")
            .env_remove("LC_ALL")
            .env_remove("WAYLAND_DISPLAY")
            .current_dir(self.dir.path())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if is_root() {
            command.uid(NOBODY).gid(NOBODY);
        }
        command
    }

    /// Adds a game from `games` in a prefix of the same runner.
    fn add_game(&self, name: &str, exe: &str, prefix: &str) {
        let exe = self.path("games").join(exe);
        let (exe, prefix) = (exe.to_str().unwrap(), self.path(prefix));
        self.json(&[
            "game",
            "add",
            "--name",
            name,
            "--exe",
            exe,
            "--prefix",
            prefix.to_str().unwrap(),
            "--runner",
            "stand-in",
        ]);
    }

    /// Starts a game and waits until it runs in `prefix`; its process.
    fn launch(&self, name: &str, prefix: &str) -> (Running, u32) {
        let game = self.path(prefix).join("game");
        let _ = fs::remove_file(&game);
        let launch = self.start(&["game", "launch", name]);
        wait_until("the game starts", || game.is_file());
        let pid = fs::read_to_string(self.path(prefix).join("pid")).unwrap();
        (launch, pid.trim().parse().unwrap())
    }

    /// Signals this home's Laufzeit that runs `args`, not its display.
    fn signal(&self, args: &str, signal: i32) {
        let program = env!("CARGO_BIN_EXE_laufzeit");
        let home = format!("XDG_RUNTIME_DIR={}\0", self.path("run").display());
        let read = |pid: &Path, name: &str| {
            let text = fs::read(pid.join(name)).unwrap_or_default();
            String::from_utf8_lossy(&text).into_owned()
        };
        let pid = fs::read_dir("/proc")
            .unwrap()
            .flatten()
            .find(|entry| {
                let line = read(&entry.path(), "cmdline").replace('\0', " ");
                line == format!("{program} {args} ")
                    && read(&entry.path(), "environ").contains(&home)
            })
            .and_then(|entry| entry.file_name().to_str()?.parse().ok())
            .expect("no such Laufzeit runs");
        // SAFETY: signals only the process found above.
        unsafe { libc::kill(pid, signal) };
    }

    /// Starts one that stays, until it's finished or the test fails.
    fn start(&self, args: &[&str]) -> Running {
        Running(self.laufzeit(args).process_group(0).spawn().unwrap())
    }

    fn run(&self, args: &[&str]) -> Output {
        self.start(args).finish()
    }

    /// For a failed test: what a command printed, and everything on stderr.
    fn all_output(&self, output: &Output) -> String {
        let errors = fs::read(self.path("stderr")).unwrap_or_default();
        let all = [&output.stdout[..], &output.stderr[..], &errors[..]].concat();
        String::from_utf8_lossy(&all).into_owned()
    }

    /// What a command that must work prints with `--json`.
    fn json(&self, args: &[&str]) -> Value {
        let output = self.run(&[&["--json"], args].concat());
        let text = self.all_output(&output);
        assert!(output.status.success(), "{args:?}: {text}");
        serde_json::from_slice(&output.stdout).unwrap_or_else(|e| panic!("{args:?}: {e}: {text}"))
    }
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + PATIENCE;
    while !done() {
        assert!(Instant::now() < deadline, "waited in vain: {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// A Laufzeit in a process group of its own, with its display.
struct Running(Child);

impl Running {
    fn finish(mut self) -> Output {
        wait_until("Laufzeit ends", || self.0.try_wait().unwrap().is_some());
        let mut output = Output {
            status: self.0.wait().unwrap(),
            stdout: Vec::new(),
            stderr: Vec::new(),
        };
        let (out, err) = (self.0.stdout.take(), self.0.stderr.take());
        out.unwrap().read_to_end(&mut output.stdout).unwrap();
        err.unwrap().read_to_end(&mut output.stderr).unwrap();
        output
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        if matches!(self.0.try_wait(), Ok(None)) {
            // SAFETY: signals only the process group `start` made for it.
            unsafe { libc::killpg(self.0.id() as i32, libc::SIGKILL) };
            let _ = self.0.wait();
        }
    }
}

#[test]
fn a_game_is_added_started_and_stopped() {
    let home = Home::new();
    let prefix = home.path("prefix");
    let exe = home.path("games/quake.exe");
    let prefix_arg = prefix.to_str().unwrap();
    let add = |name: &str, exe: &Path, more: &[&str]| {
        let exe = exe.to_str().unwrap();
        let common = [
            "game", "add", "--name", name, "--exe", exe, "--prefix", prefix_arg, "--runner",
            "stand-in",
        ];
        home.json(&[&common, more].concat())
    };

    let settings = [
        "--env",
        "TEST_VARIABLE=a value",
        "--args",
        "-dx11 \"two words\"",
    ];
    add("Quake", &exe, &settings);
    let games = home.json(&["game", "list"]);
    assert_eq!(games.as_array().unwrap().len(), 1);
    assert_eq!(games[0]["name"], "Quake");

    let launch = home.start(&["game", "launch", "quake"]);
    let started = Instant::now();
    wait_until("the game starts", || prefix.join("game").is_file());
    let seen = fs::read_to_string(prefix.join("game")).unwrap();
    let seen: Vec<&str> = seen.lines().collect();
    assert_eq!(Path::new(seen[0]), home.path("games"), "its folder");
    assert_eq!(seen[1], "a value");
    assert!(seen[2].contains("dxgi"), "DXVK isn't used: {}", seen[2]);
    assert_eq!(seen[3..], ["-dx11", "two words"]);
    let calls = fs::read_to_string(prefix.join("calls")).unwrap();
    let calls: Vec<&str> = calls.lines().collect();
    assert_eq!(calls, ["wineboot", exe.to_str().unwrap()]);
    let dll = prefix.join("drive_c/windows/system32/d3d11.dll");
    assert!(dll.exists(), "DXVK isn't in the prefix");

    let second = home.run(&["game", "launch", "quake"]);
    assert!(!second.status.success(), "it started twice");

    // Play time counts in whole seconds.
    std::thread::sleep(Duration::from_millis(1500).saturating_sub(started.elapsed()));
    home.json(&["game", "stop", "quake"]);
    launch.finish();
    let pid = fs::read_to_string(prefix.join("pid")).unwrap();
    assert!(
        !Path::new("/proc").join(pid.trim()).exists(),
        "the game still runs"
    );
    let calls = fs::read_to_string(prefix.join("calls")).unwrap();
    assert!(calls.contains("wineserver -k"), "{calls}");

    let library = home.json(&["library", "list"]);
    let playtime = &library[0]["playtime_secs"];
    assert!(playtime.as_u64().is_some_and(|secs| secs > 0), "{library}");

    // One that crashes says so, and the prefix isn't set up a second time.
    add("Crash", &home.path("games/crash.exe"), &[]);
    let crashed = home.run(&["game", "launch", "crash"]);
    assert_eq!(
        crashed.status.code(),
        Some(1),
        "{}",
        home.all_output(&crashed)
    );
    let log = home.run(&["game", "log", "crash", "--print"]);
    assert!(String::from_utf8_lossy(&log.stdout).contains("the stand-in crashes"));
    let calls = fs::read_to_string(prefix.join("calls")).unwrap();
    assert_eq!(calls.matches("wineboot").count(), 1);
}

fn runs(pid: u32) -> bool {
    let state = fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
    state
        .rsplit_once(')')
        .is_some_and(|(_, rest)| !rest.starts_with(" Z"))
}

#[test]
fn stopping_a_game_leaves_the_others_in_its_prefix_alone() {
    let home = Home::new();
    home.add_game("Quake", "quake.exe", "prefix");
    home.add_game("Doom", "doom.exe", "prefix");
    let (quake, quakes_pid) = home.launch("quake", "prefix");

    let stop = home.run(&["game", "stop", "doom"]);
    assert_eq!(stop.status.code(), Some(1), "Doom wasn't running");
    assert!(
        runs(quakes_pid),
        "stopping Doom, which didn't run, ended Quake"
    );

    let (doom, dooms_pid) = home.launch("doom", "prefix");
    home.json(&["game", "stop", "doom"]);
    doom.finish();
    assert!(!runs(dooms_pid));
    assert!(runs(quakes_pid), "stopping Doom ended Quake");

    home.json(&["game", "stop", "quake"]);
    quake.finish();
    assert!(!runs(quakes_pid));
}

#[test]
fn ctrl_c_ends_the_game_too() {
    let home = Home::new();
    home.add_game("Quake", "quake.exe", "prefix");
    let (launch, pid) = home.launch("quake", "prefix");
    std::thread::sleep(Duration::from_millis(1500));
    home.signal("game launch quake", libc::SIGINT);
    launch.finish();
    assert!(!runs(pid), "the game still runs");
    let library = home.json(&["library", "list"]);
    let playtime = library[0]["playtime_secs"].as_u64();
    assert!(playtime.is_some_and(|secs| secs > 0), "{library}");
}

/// Chromium lets one process at a time into a profile, so with the window
/// open, every command, shortcut and game started by Steam once failed.
#[test]
fn the_command_line_works_next_to_the_open_window() {
    let home = Home::new();
    let _window = home.start(&[]);
    let profile = home.path("cache/com.tristan.laufzeit/cef");
    wait_until("the window's Chromium starts", || {
        fs::symlink_metadata(profile.join("SingletonLock")).is_ok()
    });
    let games = home.json(&["game", "list"]);
    assert_eq!(games, serde_json::json!([]));
}

/// Steam and scripts go by it.
#[test]
fn a_game_that_cant_start_ends_with_an_error() {
    let home = Home::new();
    let id = "6f2c1a3e-0000-4000-8000-000000000001";
    let run = home.run(&["--run", id]);
    assert_eq!(run.status.code(), Some(1), "{}", home.all_output(&run));
}

#[test]
fn a_reader_that_stopped_is_no_crash() {
    let home = Home::new();
    let mut command = home.laufzeit(&["--json", "runner", "list"]);
    let mut child = command.spawn().unwrap();
    drop(child.stdout.take());
    let status = child.wait().unwrap();
    let stderr = fs::read_to_string(home.path("stderr")).unwrap_or_default();
    assert!(status.success(), "{status}: {stderr}");
}

#[test]
fn a_result_that_cant_be_written_is_an_error() {
    let home = Home::new();
    let mut command = home.laufzeit(&["--json", "runner", "list"]);
    let full = fs::File::create("/dev/full").unwrap();
    let status = command.stdout(full).status().unwrap();
    assert!(!status.success(), "{status}");
}

/// A config from before prefixes were noted by their `pfx`, first read while
/// the drive with the game's prefix isn't there.
#[test]
fn a_prefix_on_a_drive_that_was_gone_is_still_found() {
    let home = Home::new();
    home.add_game("Quake", "quake.exe", "drive/compat");
    let config = home.path("config/com.tristan.laufzeit/config.json");
    let mut old: Value = serde_json::from_str(&fs::read_to_string(&config).unwrap()).unwrap();
    old.as_object_mut().unwrap().remove("config_version");
    fs::write(&config, old.to_string()).unwrap();
    let _ = fs::remove_dir_all(home.path("drive"));

    home.json(&["game", "edit", "quake", "--name", "Quake II"]);
    fs::create_dir_all(home.path("drive/compat/pfx/drive_c")).unwrap();

    let games = home.json(&["game", "list"]);
    let prefix = home.path("drive/compat/pfx");
    assert_eq!(games[0]["prefix_path"], prefix.to_str().unwrap());
}

/// Wine linked `Documents` to the user's before the first setup failed: the
/// next one still gives the prefix its own.
#[test]
fn a_prefix_set_up_at_the_second_try_has_its_own_documents() {
    let home = Home::new();
    let mine = home.path("home/Documents");
    let user = home.path("prefix/drive_c/users/steamuser");
    fs::create_dir_all(&mine).unwrap();
    fs::create_dir_all(&user).unwrap();
    std::os::unix::fs::symlink(&mine, user.join("Documents")).unwrap();
    fs::write(home.path("prefix/.laufzeit-setup"), "").unwrap();
    if is_root() {
        give_to_nobody(home.dir.path());
    }
    home.add_game("Quake", "quake.exe", "prefix");
    let (launch, _) = home.launch("quake", "prefix");
    home.json(&["game", "stop", "quake"]);
    launch.finish();
    assert!(!user.join("Documents").is_symlink());
    assert!(mine.is_dir());
}

#[test]
fn own_commands_run_around_the_game() {
    let home = Home::new();
    home.add_game("Quake", "quake.exe", "a");
    let wrapper = home.path("games/wrapper");
    fs::write(
        &wrapper,
        "#!/bin/sh\necho \"$1\" > wrapped; shift\nexec \"$@\"\n",
    )
    .unwrap();
    fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o755)).unwrap();
    if is_root() {
        give_to_nobody(&home.path("games"));
    }
    let game = home.path("a/game");
    home.json(&[
        "game",
        "edit",
        "quake",
        "--wrapper",
        &format!("{} \"two words\"", wrapper.display()),
        "--before",
        &format!("test ! -e {} && echo first > before", game.display()),
        "--after",
        "echo \"$WINEPREFIX\" > after",
    ]);
    let made = |name: &str| fs::read_to_string(home.path("games").join(name)).unwrap_or_default();
    let (launch, _) = home.launch("quake", "a");
    assert_eq!(made("before"), "first\n");
    assert_eq!(made("wrapped"), "two words\n");
    assert_eq!(made("after"), "");
    home.json(&["game", "stop", "quake"]);
    launch.finish();
    assert_eq!(Path::new(made("after").trim()), home.path("a"));
}

/// Stopping a game ends what is left of it after some seconds, here a helper
/// started before it. The command after it already runs by then.
#[test]
fn stopping_a_game_lets_the_command_after_it_finish() {
    let home = Home::new();
    home.add_game("Quake", "quake.exe", "a");
    if is_root() {
        give_to_nobody(&home.path("games"));
    }
    let after = "echo begun > begun; sleep 8; echo done > after";
    home.json(&[
        "game",
        "edit",
        "quake",
        "--before",
        "sleep 300 &",
        "--after",
        after,
    ]);
    let (launch, _) = home.launch("quake", "a");
    home.json(&["game", "stop", "quake"]);
    launch.finish();
    assert!(home.path("games/begun").is_file());
    assert!(home.path("games/after").is_file(), "it was cut off");
}
