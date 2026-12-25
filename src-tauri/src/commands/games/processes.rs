//! A game's processes: finding them by their marker, signalling them, and
//! telling the game's own programs from Wine's.

use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::time::{Duration, Instant};

use uuid::Uuid;

use super::stop::STOP_STEP;

/// PIDs of every process below `root`, from each process's `PPid:` in
/// `/proc/<pid>/status` — the same way umu walks its own process tree.
pub(super) fn process_descendants(root: u32) -> Vec<u32> {
    let Ok(entries) = fs::read_dir("/proc") else {
        return Vec::new();
    };
    let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
    for entry in entries.flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|n| n.parse::<u32>().ok())
        else {
            continue;
        };
        let Ok(status) = fs::read_to_string(entry.path().join("status")) else {
            continue;
        };
        let Some(ppid) = status
            .lines()
            .find_map(|line| line.strip_prefix("PPid:"))
            .and_then(|value| value.trim().parse::<u32>().ok())
        else {
            continue;
        };
        children.entry(ppid).or_default().push(pid);
    }

    let mut descendants = Vec::new();
    let mut seen = HashSet::new();
    let mut queue = vec![root];
    while let Some(pid) = queue.pop() {
        for &child in children.get(&pid).into_iter().flatten() {
            if seen.insert(child) {
                descendants.push(child);
                queue.push(child);
            }
        }
    }
    descendants
}

/// Whether `pid` is still actually running — a zombie (exited, just not
/// reaped yet) counts as gone.
pub(super) fn process_running(pid: u32) -> bool {
    fs::read_to_string(format!("/proc/{pid}/stat"))
        .ok()
        .and_then(|stat| {
            stat.rsplit_once(')')
                .map(|(_, rest)| !rest.trim_start().starts_with('Z'))
        })
        .unwrap_or(false)
}

fn send_signal(pid: u32, signal: libc::c_int) {
    // SAFETY: kill(2) has no memory-safety preconditions; a pid that's
    // already gone just makes it fail with ESRCH, which is fine here.
    unsafe {
        libc::kill(pid as libc::pid_t, signal);
    }
}

/// Grace period between SIGTERM and SIGKILL in `kill_process_tree`.
pub(super) const KILL_GRACE_PERIOD: Duration = Duration::from_secs(3);

/// SIGTERMs `root`, gives it `KILL_GRACE_PERIOD` to shut down, then
/// SIGKILLs whatever is left of it and its whole process tree.
///
/// For a Proton game this is effectively "kill the container": umu-run
/// registers itself as a child subreaper, so every process of the game's
/// session — including ones that daemonize, like wineserver — stays
/// somewhere below it rather than escaping to init, and it forwards a
/// SIGTERM to that entire tree itself.
pub(super) async fn kill_process_tree(root: u32) {
    // Collected before signalling anything: once `root` is gone, its
    // orphaned descendants get reparented away and can't be found through it
    // anymore.
    let mut targets = process_descendants(root);
    send_signal(root, libc::SIGTERM);

    let deadline = Instant::now() + KILL_GRACE_PERIOD;
    while process_running(root) && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }

    if process_running(root) {
        targets.extend(process_descendants(root));
        targets.push(root);
    }
    for pid in targets {
        if process_running(pid) {
            send_signal(pid, libc::SIGKILL);
        }
    }
}

/// Turns `text` into a `pkill -f` pattern (a POSIX extended regex) that
/// matches it literally. Metacharacters are escaped — game paths routinely
/// contain them, e.g. the parentheses in `Program Files (x86)`, which would
/// otherwise make the pattern silently never match. The first character is
/// wrapped in a bracket expression so the pattern doesn't match its own
/// literal text: through `distrobox-host-exec` (see `runner_command`), the
/// relay process carrying the pattern as an argument is visible to the
/// host-side pkill, which would otherwise kill it too.
pub(super) fn pkill_pattern(text: &str) -> String {
    let mut pattern = String::with_capacity(text.len() + 2);
    for (i, c) in text.chars().enumerate() {
        if i == 0 {
            pattern.push('[');
            if c == '\\' || c == '^' || c == ']' {
                // Can't be escaped inside a bracket expression; the escaped
                // form below matches the same character without one.
                pattern.pop();
            } else {
                pattern.push(c);
                pattern.push(']');
                continue;
            }
        }
        if "\\^$.|?*+()[]{}".contains(c) {
            pattern.push('\\');
        }
        pattern.push(c);
    }
    pattern
}

/// Set in every game's environment, with the game's id. Every process of
/// the game inherits it, so `marked_processes` finds all of them by reading
/// `/proc/<pid>/environ` — also the ones `process_descendants` can't reach:
/// in a Flatpak, pressure-vessel's container runs below the Flatpak portal,
/// not below umu-run, and wine's daemons below the sandbox's PID 1. The
/// same as Lutris' `LUTRIS_GAME_UUID`.
pub(crate) const GAME_ID_VAR: &str = "LAUFZEIT_GAME_ID";

/// The game's running processes, by `GAME_ID_VAR` in their environment.
pub(super) fn marked_processes(id: Uuid) -> Vec<u32> {
    marked_processes_in(Path::new("/proc"), id)
}

/// The user's own browser: a game that opens a page may be what starts it,
/// which hands it the marker. It isn't part of the game, and stopping the
/// game must not close it.
fn is_browser(exe: &Path) -> bool {
    const BROWSERS: &[&str] = &[
        "brave",
        "chrome",
        "chromium",
        "epiphany",
        "falkon",
        "firefox",
        "floorp",
        "konqueror",
        "librewolf",
        "msedge",
        "opera",
        "vivaldi",
        "waterfox",
        "zen",
    ];
    exe.file_name()
        .and_then(|name| name.to_str())
        .and_then(|name| name.split(['-', '.', '_', ' ']).next())
        .is_some_and(|name| BROWSERS.contains(&name))
}

/// Whether a command line is that of a Windows program of the game's own:
/// not one of Wine's (services, explorer, ...), which stay around for a
/// while or for as long as anything runs in the prefix, and not a crash
/// reporter that outlives its game.
pub(super) fn is_games_program(cmdline: &[u8]) -> bool {
    // As they appear when started without a path; with one, a program of the
    // same name is the game's (`C:\Games\x\Start.exe`).
    const WINE_PROGRAMS: &[&str] = &[
        "cmd.exe",
        "conhost.exe",
        "explorer.exe",
        "plugplay.exe",
        "rpcss.exe",
        "rundll32.exe",
        "services.exe",
        "start.exe",
        "svchost.exe",
        "tabtip.exe",
        "winedevice.exe",
        "winemenubuilder.exe",
    ];
    let program = cmdline
        .split(|&b| b == 0)
        .take(3)
        .map(|arg| {
            String::from_utf8_lossy(arg)
                .to_lowercase()
                .replace('\\', "/")
        })
        .find(|arg| arg.ends_with(".exe"));
    program.is_some_and(|program| {
        let name = program.rsplit('/').next().unwrap_or_default();
        let wines_own = program.contains(":/windows/") || WINE_PROGRAMS.contains(&program.as_str());
        let reporter = ["crashhandler", "crashreport", "crashpad", "crashsender"]
            .iter()
            .any(|word| name.replace(['_', '-'], "").contains(word));
        !wines_own && !reporter
    })
}

/// Waits until none of the game's own programs run any more: a launcher
/// often starts the game and exits, which isn't the end of the session.
/// Whether there were any. Proton games don't need this, umu-run waits for
/// the whole session itself.
pub(super) async fn outlasting_programs_end(id: Uuid) -> bool {
    let running = || {
        marked_processes(id).into_iter().any(|pid| {
            fs::read(format!("/proc/{pid}/cmdline")).is_ok_and(|line| is_games_program(&line))
        })
    };
    let mut any = false;
    let mut quiet = 0;
    // Twice in a row, in case one program is just starting the next.
    while quiet < 2 {
        if running() {
            (any, quiet) = (true, 0);
        } else {
            quiet += 1;
        }
        if quiet < 2 {
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    }
    any
}

/// `marked_processes`, with `/proc` at `proc_dir`.
pub(super) fn marked_processes_in(proc_dir: &Path, id: Uuid) -> Vec<u32> {
    all_marked_processes_in(proc_dir)
        .into_iter()
        .filter_map(|(game, pid)| (game == id).then_some(pid))
        .collect()
}

/// The running processes of all games, each with its game. Zombies don't
/// count: a process that exited but wasn't reaped yet is gone for the game.
pub(super) fn all_marked_processes_in(proc_dir: &Path) -> Vec<(Uuid, u32)> {
    let prefix = format!("{GAME_ID_VAR}=");
    let Ok(entries) = fs::read_dir(proc_dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|entry| {
            let pid = entry.file_name().to_str()?.parse::<u32>().ok()?;
            let environ = fs::read(entry.path().join("environ")).ok()?;
            let game = environ.split(|&b| b == 0).find_map(|var| {
                let id = var.strip_prefix(prefix.as_bytes())?;
                Uuid::try_parse_ascii(id).ok()
            })?;
            let stat = fs::read_to_string(entry.path().join("stat")).ok()?;
            let zombie = stat
                .rsplit_once(')')
                .is_some_and(|(_, rest)| rest.trim_start().starts_with('Z'));
            let browser = fs::read_link(entry.path().join("exe")).is_ok_and(|exe| is_browser(&exe));
            (!zombie && !browser).then_some((game, pid))
        })
        .collect()
}

/// The games with processes this process can see, by going through all
/// processes once. The limits of `game_processes_visible` apply.
pub(crate) fn games_with_processes() -> HashSet<Uuid> {
    all_marked_processes_in(Path::new("/proc"))
        .into_iter()
        .map(|(game, _)| game)
        .collect()
}

/// Whether this process can see any of the game's processes by their
/// marker. Not in a distrobox, where the game runs on the host and its
/// environment can't be read from inside the container; not from another
/// Flatpak instance, which has a PID namespace of its own.
pub fn game_processes_visible(id: Uuid) -> bool {
    !marked_processes(id).is_empty()
}

/// Whether a command line is that of a part of Wine that everything in a
/// prefix shares, no matter which game's start brought it up.
pub(super) fn serves_the_prefix(cmdline: &[u8]) -> bool {
    const SHARED: &[&str] = &[
        "explorer.exe",
        "plugplay.exe",
        "rpcss.exe",
        "services.exe",
        "svchost.exe",
        "tabtip.exe",
        "winedevice.exe",
        "wineserver",
        "wineserver32",
        "wineserver64",
    ];
    let program = cmdline.split(|&b| b == 0).next().unwrap_or_default();
    let program = String::from_utf8_lossy(program).to_lowercase();
    let name = program.rsplit(['/', '\\']).next().unwrap_or_default();
    let wines_own = !name.ends_with(".exe") || program.contains(":\\windows\\") || program == name;
    wines_own && SHARED.contains(&name)
}

/// The game's marked processes without what serves the whole prefix.
pub(super) fn own_processes(id: Uuid) -> Vec<u32> {
    let mut pids = marked_processes(id);
    pids.retain(|&pid| !process_serves_the_prefix(pid));
    pids
}

fn process_serves_the_prefix(pid: u32) -> bool {
    fs::read(format!("/proc/{pid}/cmdline")).is_ok_and(|line| serves_the_prefix(&line))
}

/// Whether another game than `id` runs in `prefix`.
pub(super) fn others_in_prefix(id: Uuid, prefix: &str) -> bool {
    all_marked_processes_in(Path::new("/proc"))
        .into_iter()
        .filter(|(game, pid)| *game != id && !process_serves_the_prefix(*pid))
        .any(|(_, pid)| {
            let environ = fs::read(format!("/proc/{pid}/environ")).unwrap_or_default();
            let theirs = environ
                .split(|&b| b == 0)
                .find_map(|var| var.strip_prefix(b"WINEPREFIX="));
            theirs.is_some_and(|theirs| Path::new(OsStr::from_bytes(theirs)) == Path::new(prefix))
        })
}

/// Waits up to `timeout` for the last process that `find` finds to end;
/// whether it did.
pub(super) async fn processes_end(find: impl Fn() -> Vec<u32>, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    loop {
        if find().is_empty() {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
}

/// Sends `signal` to the processes that `find` finds, then gives them
/// `STOP_STEP` to end; whether they did.
pub(super) async fn signal_processes(find: impl Fn() -> Vec<u32>, signal: libc::c_int) -> bool {
    for pid in find() {
        send_signal(pid, signal);
    }
    processes_end(find, STOP_STEP).await
}
