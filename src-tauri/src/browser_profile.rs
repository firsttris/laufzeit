//! Which folder Chromium keeps its data in. Chromium lets one process at a
//! time into a profile and ends any other, and every Laufzeit starts it, with
//! a window or without: the command line, a game Steam started, a second
//! start that only hands its arguments to the open window. So the window
//! keeps its profile, with the remembered view, and each of the others takes
//! a spare one no running Laufzeit uses.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::env::Env;
use crate::lock::LockExt;
use crate::migration::own_cache_dir;

/// More processes than ever run at once.
const SPARES: usize = 64;

/// Marks the profile as taken until this process ends, however it ends.
static TAKEN: Mutex<Option<File>> = Mutex::new(None);

/// The profile for this process. `None` leaves it to the runtime's default,
/// when the cache folder can't be written to.
pub(crate) fn claim(env: Env, with_window: bool) -> Option<PathBuf> {
    let (profile, lock) = claim_in(&own_cache_dir(env)?, with_window)?;
    *TAKEN.locked() = Some(lock);
    Some(profile)
}

fn claim_in(cache: &Path, with_window: bool) -> Option<(PathBuf, File)> {
    // The runtime's own default, so the window finds what it remembered.
    let window = with_window.then(|| cache.join("cef"));
    let spares = (0..SPARES).map(|n| cache.join("cef-spare").join(n.to_string()));
    window.into_iter().chain(spares).find_map(|profile| {
        fs::create_dir_all(&profile).ok()?;
        // Next to the profile, which may be deleted to clear it.
        let lock = File::create(profile.with_extension("lock")).ok()?;
        lock.try_lock().ok()?;
        Some((profile, lock))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::TestDir;

    #[test]
    fn no_two_processes_share_a_profile() {
        let cache = TestDir::new("browser-profile");
        let claim = |with_window| claim_in(&cache, with_window).unwrap();

        // The command line leaves the window's profile alone.
        let (command, _command) = claim(false);
        assert_eq!(command, cache.join("cef-spare/0"));
        let (window, held) = claim(true);
        assert_eq!(window, cache.join("cef"));

        // A second start next to an open window still gets one.
        let (second, _second) = claim(true);
        assert_eq!(second, cache.join("cef-spare/1"));

        // Given back when its process ends.
        drop(held);
        assert_eq!(claim(true).0, cache.join("cef"));
    }
}
