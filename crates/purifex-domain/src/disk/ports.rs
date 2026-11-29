//! What a scan needs from the system.

use super::{Places, RawFolder, VolumeUse, WalkWatch};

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
    /// The folders of the person that known places hang from.
    fn places(&self) -> Places;
    /// What the volume says of itself, when `root` is the root of a volume.
    fn use_of(&self, root: &str) -> Result<Option<VolumeUse>, String>;
}
