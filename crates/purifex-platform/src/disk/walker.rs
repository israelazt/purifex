//! Walks a folder with several threads, reading each folder's entries in batches (the form
//! chosen in task 1.1 of `docs/DISK_CLEANER_PLAN.md`). Links to other folders are not
//! followed, what is only in the cloud is not touched, sizes are bytes on disk and a file
//! with several names counts once.

use std::collections::HashSet;
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use purifex_domain::disk::category::mark_of;
use purifex_domain::disk::{DiskWalker, RawFolder, WalkWatch, Walked};

use super::win::{self, Entry};

/// Measured on a full disk: 1 thread 251 s, 4 threads 105 s, 8 threads 59 s.
const THREADS: usize = 8;
/// The lengths of the names of the proof files: other names are not even converted.
const MARK_LENGTHS: std::ops::RangeInclusive<usize> = 10..=12;
/// How deep below the root the places of the partial list are (`C:\Users\name`).
const PLACE_DEPTH: usize = 2;
const DIRECTORY: u32 = 0x10;
const REPARSE: u32 = 0x400;
/// Offline, recall on open, recall on data access: the content is not here.
const CLOUD_ONLY: u32 = 0x1000 | 0x4_0000 | 0x40_0000;
/// A reparse tag with this bit points somewhere else (junction, symlink).
const NAME_SURROGATE: u32 = 0x2000_0000;
/// An entry of a file this big that says it takes nothing is asked about by itself:
/// compressed system files (WOF) do that. Smaller files live inside the file table.
const ASK_ABOUT_ZERO_FROM: u64 = 4096;

/// A folder that waits to be read, with its place in the list of the result.
struct Waiting {
    path: PathBuf,
    place: usize,
    depth: usize,
    /// The folder near the root under which its bytes are shown while the walk goes.
    near: Arc<str>,
}

impl Waiting {
    fn child(&self, name: OsString, place: usize) -> Self {
        let path = self.path.join(name);
        let depth = self.depth + 1;
        let near = if depth <= PLACE_DEPTH {
            path.display().to_string().into()
        } else {
            self.near.clone()
        };
        Self {
            path,
            place,
            depth,
            near,
        }
    }
}

#[derive(Default)]
struct State {
    waiting: Vec<Waiting>,
    /// Threads reading a folder: while there is one, more folders may arrive.
    busy: usize,
    found: Walked,
    /// The files already counted, by their id on the volume.
    seen: HashSet<u64>,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    wake: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The next folder, or `None` when nothing waits and nobody can add more.
    fn next(&self, watch: &WalkWatch) -> Option<Waiting> {
        let mut state = self.lock();
        loop {
            if watch.cancelled() {
                return None;
            }
            if let Some(found) = state.waiting.pop() {
                state.busy += 1;
                return Some(found);
            }
            if state.busy == 0 {
                return None;
            }
            state = self
                .wake
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Puts what a folder held into the result and its subfolders in the queue.
    fn take(&self, folder: &Waiting, read: Counted, watch: &WalkWatch) {
        let mut state = self.lock();
        let (mut files, mut bytes) = (0, 0);
        for (id, size) in read.files {
            if state.seen.insert(id) {
                files += 1;
                bytes += size;
            } else {
                state.found.repeated_names += 1;
                state.found.repeated_bytes += size;
            }
        }
        if let Some(slot) = state.found.folders.get_mut(folder.place) {
            (slot.files, slot.bytes, slot.marks) = (files, bytes, read.marks);
        }
        for name in read.subfolders {
            let place = state.found.folders.len();
            state.found.folders.push(RawFolder {
                parent: Some(folder.place),
                name: name.to_string_lossy().into_owned(),
                ..RawFolder::default()
            });
            state.waiting.push(folder.child(name, place));
        }
        state.found.links += read.links;
        state.found.cloud_only += read.cloud_only;
        let shown = folder.path.display().to_string();
        if read.failed {
            state.found.unreadable.push(shown.clone());
        }
        state.busy -= 1;
        drop(state);
        self.wake.notify_all();
        watch.add(&shown, &folder.near, files, bytes);
    }
}

/// What one folder holds directly.
#[derive(Default)]
struct Counted {
    /// The id and the bytes on disk of each file.
    files: Vec<(u64, u64)>,
    subfolders: Vec<OsString>,
    links: u64,
    cloud_only: u64,
    failed: bool,
    /// The proof files it holds (see the categories of the domain).
    marks: u8,
}

fn count(path: &Path, entries: &[Entry]) -> Counted {
    let mut counted = Counted::default();
    for entry in entries {
        if entry.attributes & REPARSE != 0 && entry.reparse_tag & NAME_SURROGATE != 0 {
            counted.links += 1;
        } else if entry.attributes & CLOUD_ONLY != 0 {
            counted.cloud_only += 1;
        } else if entry.attributes & DIRECTORY != 0 {
            counted.subfolders.push(OsString::from_wide(&entry.name));
        } else {
            let mut size = entry.allocated;
            if size == 0 && entry.logical >= ASK_ABOUT_ZERO_FROM {
                let file = path.join(OsString::from_wide(&entry.name));
                size = win::size_on_disk(&file).unwrap_or(0);
            }
            if MARK_LENGTHS.contains(&entry.name.len()) {
                counted.marks |= mark_of(&String::from_utf16_lossy(&entry.name));
            }
            counted.files.push((entry.id, size));
        }
    }
    counted
}

fn work(shared: &Shared, watch: &WalkWatch) {
    let mut buffer = vec![0u64; 8 * 1024];
    let mut entries = Vec::new();
    while let Some(folder) = shared.next(watch) {
        entries.clear();
        // A reading that fails half way keeps what it got and says the folder is not whole.
        let failed = win::entries(&folder.path, &mut buffer, &mut entries).is_err();
        let mut read = count(&folder.path, &entries);
        read.failed = failed;
        shared.take(&folder, read, watch);
    }
    // A cancelled walk must wake the threads that wait for more.
    shared.wake.notify_all();
}

pub struct WindowsDiskWalker;

impl DiskWalker for WindowsDiskWalker {
    fn walk(&self, root: &str, watch: &WalkWatch) -> Result<Option<Walked>, String> {
        let path = std::path::absolute(root).map_err(|e| format!("ruta no válida {root}: {e}"))?;
        // The root must be readable: otherwise there is nothing to say about it.
        win::entries(&path, &mut vec![0u64; 8 * 1024], &mut Vec::new())
            .map_err(|e| format!("no se puede leer {root}: {e}"))?;
        let shared = Shared::default();
        {
            let mut state = shared.lock();
            state.found.folders.push(RawFolder {
                name: path.display().to_string(),
                ..RawFolder::default()
            });
            let near = path.display().to_string().into();
            state.waiting.push(Waiting {
                path,
                place: 0,
                depth: 0,
                near,
            });
        }
        std::thread::scope(|scope| {
            for _ in 0..THREADS {
                scope.spawn(|| work(&shared, watch));
            }
        });
        if watch.cancelled() {
            return Ok(None);
        }
        let state = shared
            .state
            .into_inner()
            .unwrap_or_else(PoisonError::into_inner);
        let mut found = state.found;
        found.unreadable.sort();
        Ok(Some(found))
    }
}
