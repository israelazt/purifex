//! How a walk goes: what it tells while it reads, and how it is asked to stop.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::Part;

/// What a scan has seen so far. Everything in it is partial.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DiskProgress {
    pub files: u64,
    pub bytes: u64,
    pub seconds: u64,
    /// The last folder that was read.
    pub current: String,
    /// The places that take most among what was read, the biggest first.
    pub largest: Vec<Part>,
}

#[derive(Debug, Default)]
struct Seen {
    files: u64,
    bytes: u64,
    current: String,
    /// The bytes read under each place near the root; no byte is under two of them.
    places: HashMap<String, u64>,
}

/// Shared between the walk and whoever watches it.
#[derive(Debug, Default)]
pub struct WalkWatch {
    seen: Mutex<Seen>,
    cancel: AtomicBool,
}

impl WalkWatch {
    fn lock(&self) -> MutexGuard<'_, Seen> {
        self.seen.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The walk read `folder`, whose bytes count in `place`.
    pub fn add(&self, folder: &str, place: &str, files: u64, bytes: u64) {
        let mut seen = self.lock();
        seen.files += files;
        seen.bytes += bytes;
        seen.current.clear();
        seen.current.push_str(folder);
        match seen.places.get_mut(place) {
            Some(total) => *total += bytes,
            None => {
                seen.places.insert(place.to_string(), bytes);
            }
        }
    }

    /// What was read so far, with the `count` places that take most.
    pub fn progress(&self, count: usize, seconds: u64) -> DiskProgress {
        let seen = self.lock();
        let mut places: Vec<(&String, &u64)> =
            seen.places.iter().filter(|(_, b)| **b > 0).collect();
        places.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
        DiskProgress {
            files: seen.files,
            bytes: seen.bytes,
            seconds,
            current: seen.current.clone(),
            largest: places
                .into_iter()
                .take(count)
                .map(|(path, bytes)| Part {
                    path: path.clone(),
                    bytes: *bytes,
                    rest: false,
                })
                .collect(),
        }
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_progress_adds_by_place_and_lists_the_biggest_first() {
        let watch = WalkWatch::default();
        watch.add(r"C:\a", r"C:\a", 1, 10);
        watch.add(r"C:\b", r"C:\b", 1, 30);
        watch.add(r"C:\a\x\y", r"C:\a", 2, 40);
        watch.add(r"C:\empty", r"C:\empty", 0, 0);
        let p = watch.progress(5, 3);
        assert_eq!((p.files, p.bytes, p.seconds), (4, 80, 3));
        assert_eq!(p.current, r"C:\empty");
        let places: Vec<_> = p.largest.iter().map(|p| (&p.path[..], p.bytes)).collect();
        assert_eq!(places, [(r"C:\a", 50), (r"C:\b", 30)]);
        assert_eq!(watch.progress(1, 0).largest.len(), 1);
    }
}
