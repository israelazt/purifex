//! What a scan needs from the system.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use super::{RawFolder, VolumeUse};

/// What a walk tells while it goes, and how it is asked to stop. Shared between threads.
#[derive(Debug, Default)]
pub struct WalkWatch {
    files: AtomicU64,
    bytes: AtomicU64,
    cancel: AtomicBool,
}

impl WalkWatch {
    pub fn add(&self, files: u64, bytes: u64) {
        self.files.fetch_add(files, Ordering::Relaxed);
        self.bytes.fetch_add(bytes, Ordering::Relaxed);
    }

    /// Files and bytes counted so far.
    pub fn counted(&self) -> (u64, u64) {
        (
            self.files.load(Ordering::Relaxed),
            self.bytes.load(Ordering::Relaxed),
        )
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
}

/// What a walk found.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Walked {
    /// The folders, the root first and every parent before its children.
    pub folders: Vec<RawFolder>,
    pub unreadable: Vec<String>,
    pub links: u64,
    pub cloud_only: u64,
    pub repeated_names: u64,
    pub repeated_bytes: u64,
}

/// Reads every folder under a root. It changes nothing.
pub trait DiskWalker: Send + Sync {
    /// `None` when it was asked to stop. `Err` when the root itself cannot be read; a folder
    /// below that cannot be read is listed in the result.
    fn walk(&self, root: &str, watch: &WalkWatch) -> Result<Option<Walked>, String>;
}

/// The volumes of the computer.
pub trait Volumes: Send + Sync {
    /// The root of the volume where the system is (`C:\`).
    fn system_root(&self) -> String;
    /// What the volume says of itself, when `root` is the root of a volume.
    fn use_of(&self, root: &str) -> Result<Option<VolumeUse>, String>;
}
