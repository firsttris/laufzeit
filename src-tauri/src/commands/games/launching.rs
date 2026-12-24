//! Which games are being launched: one launch per game at a time, across all
//! of Laufzeit's processes, and cancelling one.

use std::collections::hash_map::Entry;
use std::collections::HashMap;
use std::fs;
use std::future::Future;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tokio::sync::Notify;
use uuid::Uuid;

use super::processes::signal_marked_processes;
use super::stop::kill_running_game;
use super::RunningGames;
use crate::env::{self, Env};
use crate::lock::LockExt;

tokio::task_local! {
    /// The game being launched, for everything its launch runs on the way:
    /// `runner_command` marks those processes as the game's too (see
    /// `GAME_ID_VAR`), so a launch cancelled halfway takes them along.
    pub(super) static LAUNCH: Uuid;
}

/// `GAME_ID_VAR`'s value while a launch is being prepared.
pub(crate) fn launch_marker() -> Option<String> {
    LAUNCH.try_with(Uuid::to_string).ok()
}

/// Games with a `launch_game` in progress, from the click until the game
/// exits. Unlike `RunningGames`, this also covers the preparation before
/// the process is spawned (umu/DXVK/wine-mono downloads, prefix setup),
/// which can take a while without any window showing up.
///
/// Each claim also holds a lock file per game (see `lock_launch_file`),
/// which is what makes it visible to other Laufzeit processes: a game Steam
/// started via `--run` runs in a windowless Laufzeit of its own, and the
/// open one must neither start it a second time nor delete its prefix.
#[derive(Default)]
pub struct LaunchingGames(Mutex<HashMap<Uuid, Arc<Notify>>>);

impl LaunchingGames {
    /// Marks `id` as launching, or `None` if it already is — in this
    /// process or another one.
    pub(crate) fn claim(&self, id: Uuid) -> Option<LaunchGuard<'_>> {
        // The lock is released before a guard exists: dropping one locks
        // again (and must never happen for a refused claim, whose drop
        // would end the launch already in progress).
        let cancelled = Arc::new(Notify::new());
        match self.0.locked().entry(id) {
            Entry::Occupied(_) => return None,
            Entry::Vacant(entry) => entry.insert(cancelled.clone()),
        };
        let mut guard = LaunchGuard {
            launching: self,
            id,
            cancelled,
            _lock_file: None,
        };
        // Refused by another process: dropping the guard takes `id` back
        // out of this process's set, where it was only just inserted.
        guard._lock_file = lock_launch_file(id).ok()?;
        Some(guard)
    }

    /// The games launching or running in this process.
    pub(crate) fn ids(&self) -> Vec<Uuid> {
        self.0.locked().keys().copied().collect()
    }

    /// Asks the launch of `id` to end before the game starts (see
    /// `launch_game`); whether there is one.
    pub(super) fn cancel(&self, id: Uuid) -> bool {
        let launch = self.0.locked().get(&id).cloned();
        launch.inspect(|launch| launch.notify_one()).is_some()
    }
}

/// Keeps a game in `LaunchingGames` until dropped.
pub(crate) struct LaunchGuard<'a> {
    pub(super) launching: &'a LaunchingGames,
    pub(super) id: Uuid,
    /// Woken by `LaunchingGames::cancel`, also when that came first.
    pub(super) cancelled: Arc<Notify>,
    /// Held locked for as long as the guard lives; closing it unlocks it,
    /// and so does the process ending in any way.
    pub(super) _lock_file: Option<fs::File>,
}

/// Where the per-game lock files live: the user's runtime directory, which
/// every Laufzeit process of the same user shares, including one started by
/// Steam.
pub(super) fn launch_lock_dir(env: Env) -> PathBuf {
    match env("XDG_RUNTIME_DIR") {
        Some(dir) => PathBuf::from(dir).join("laufzeit"),
        // SAFETY: getuid(2) can't fail and has no preconditions.
        None => std::env::temp_dir().join(format!("laufzeit-{}", unsafe { libc::getuid() })),
    }
}

/// Locks the game's lock file, `Err` if another process holds it. A file
/// that can't be created or locked for any other reason gives `Ok(None)`:
/// the launch then goes ahead, guarded only within this process as before.
fn lock_launch_file(id: Uuid) -> Result<Option<fs::File>, ()> {
    let dir = launch_lock_dir(&env::process);
    if fs::create_dir_all(&dir).is_err() {
        return Ok(None);
    }
    let Ok(file) = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join(format!("{id}.lock")))
    else {
        return Ok(None);
    };
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(fs::TryLockError::WouldBlock) => Err(()),
        Err(fs::TryLockError::Error(_)) => Ok(None),
    }
}

impl Drop for LaunchGuard<'_> {
    fn drop(&mut self) {
        self.launching.0.locked().remove(&self.id);
    }
}

/// Whether a launch holds the game's lock file, i.e. is starting or running
/// it: one of another Laufzeit process, or of this one.
pub(crate) fn launch_locked_elsewhere(id: Uuid) -> bool {
    lock_launch_file(id).is_err()
}

/// Runs a launch to its end, or until it's cancelled: `None` then.
pub(super) async fn run_unless_cancelled<T>(
    running: &RunningGames,
    guard: &LaunchGuard<'_>,
    launch: impl Future<Output = T>,
) -> Option<T> {
    let launch = LAUNCH.scope(guard.id, launch);
    tokio::pin!(launch);
    tokio::select! {
        result = &mut launch => return Some(result),
        () = guard.cancelled.notified() => {}
    }
    // It may have started in the very moment it was cancelled.
    if running.0.locked().contains_key(&guard.id) {
        let _ = kill_running_game(running, guard.id).await;
        return Some(launch.await);
    }
    // What the launch had running: setting up the prefix, an installer. It
    // still holds the prefix meanwhile, so that whatever waits for that
    // doesn't begin next to it.
    if !signal_marked_processes(guard.id, libc::SIGTERM).await {
        signal_marked_processes(guard.id, libc::SIGKILL).await;
    }
    None
}
