//! What the stores' tools print about trouble that their exit code hides, or
//! that keeps them from ever ending.

use std::collections::BTreeSet;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::lock::LockExt;

/// How long a download may stand still while it only fails.
const STALL: Duration = Duration::from_secs(120);

/// How many failed tries in a row make a download that stands still a lost
/// connection, and how many of them the log gets: Legendary tries again right
/// away and forever, thousands of times a minute without a connection.
const FAILURES: usize = 20;

pub(super) struct Watch(Mutex<Seen>);

struct Seen {
    percent: f64,
    moved: Instant,
    /// Failed tries since then.
    failures: usize,
    unwritten: BTreeSet<String>,
    broken: bool,
}

impl Default for Watch {
    fn default() -> Self {
        Watch(Mutex::new(Seen {
            percent: 0.0,
            moved: Instant::now(),
            failures: 0,
            unwritten: BTreeSet::new(),
            broken: false,
        }))
    }
}

/// Legendary's `Chunk download for … failed: (…), retrying...` and the like.
fn is_failed_try(line: &str) -> bool {
    ["Chunk download for ", "Download for ", "Job for "]
        .iter()
        .any(|start| line.contains(start))
        && line.contains("failed")
}

/// The file in Legendary's `Writing for … failed!`, which it goes on after.
fn unwritten_file(line: &str) -> Option<&str> {
    let (_, rest) = line.split_once("Writing for ")?;
    rest.strip_suffix(" failed!")
}

impl Watch {
    /// Takes note of a line; whether it belongs in the log.
    pub(super) fn line(&self, line: &str, progress: Option<f64>) -> bool {
        let mut seen = self.0.locked();
        if let Some(percent) = progress {
            if percent != seen.percent {
                seen.percent = percent;
                seen.moved = Instant::now();
                seen.failures = 0;
            }
        } else if let Some(file) = unwritten_file(line) {
            seen.unwritten.insert(file.to_string());
        } else if is_failed_try(line) {
            seen.failures += 1;
            return seen.failures <= FAILURES;
        } else if line.contains("Checksum error for ") {
            // Nile's, which counts the file as downloaded all the same.
            seen.broken = true;
        }
        true
    }

    pub(super) fn unwritten(&self) -> bool {
        !self.0.locked().unwritten.is_empty()
    }

    pub(super) fn unwritten_files(&self) -> BTreeSet<String> {
        self.0.locked().unwritten.clone()
    }

    pub(super) fn broken(&self) -> bool {
        self.0.locked().broken
    }

    /// Whether going on is of no use.
    pub(super) fn gives_up(&self) -> bool {
        self.gives_up_at(Instant::now())
    }

    fn gives_up_at(&self, now: Instant) -> bool {
        let seen = self.0.locked();
        !seen.unwritten.is_empty()
            || (seen.failures >= FAILURES && now.duration_since(seen.moved) >= STALL)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FAILED: &str = "[DLWorker 1] WARNING: Chunk download for 5A failed: \
        (ConnectionError(MaxRetryError('…'))), retrying...";

    #[test]
    fn a_download_that_only_fails_is_given_up() {
        let watch = Watch::default();
        let later = Instant::now() + STALL + Duration::from_secs(5);
        watch.line("= Progress: 12.00%", Some(12.0));
        let logged = (0..1000).filter(|_| watch.line(FAILED, None)).count();
        assert_eq!(logged, FAILURES);
        assert!(!watch.gives_up(), "it may come back");
        // Legendary goes on saying where it is.
        watch.line("= Progress: 12.00%", Some(12.0));
        assert!(watch.gives_up_at(later));
        watch.line("= Progress: 12.01%", Some(12.01));
        assert!(!watch.gives_up_at(later));
    }

    #[test]
    fn a_slow_download_isnt_given_up() {
        let watch = Watch::default();
        watch.line(FAILED, None);
        assert!(!watch.gives_up_at(Instant::now() + STALL * 10));
    }

    #[test]
    fn a_file_that_cant_be_written_ends_it() {
        let watch = Watch::default();
        assert!(watch.line(
            "[DLManager] CRITICAL: Writing for Data/a b.pak failed!",
            None
        ));
        assert!(watch.gives_up() && watch.unwritten());
        assert!(watch.unwritten_files().contains("Data/a b.pak"));
    }

    #[test]
    fn a_wrong_checksum_is_noticed() {
        let watch = Watch::default();
        watch.line("Checksum error for /games/x/data.bin", None);
        assert!(watch.broken() && !watch.gives_up());
    }
}
