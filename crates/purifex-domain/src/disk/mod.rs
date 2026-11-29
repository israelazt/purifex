//! What takes the room of a disk: the tree of folders of a scan and how much of the volume it
//! explains. See `docs/DISK_CLEANER_PLAN.md`.

mod browse;
mod coverage;
mod ports;
mod progress;
mod tree;

pub use browse::{DiskBrowse, DiskNav, DiskTab};
pub use coverage::{Coverage, VolumeUse};
pub use ports::{DiskWalker, Volumes, Walked};
pub use progress::{DiskProgress, WalkWatch};
pub use tree::{Folder, Part, RawFolder, ScanTree};

use serde::Serialize;

/// Folders smaller than this are added to their parent and not kept by themselves.
pub const KEEP_FROM: u64 = 64 << 20;
/// How many parts of the disk are shown.
pub const SHOWN_PARTS: usize = 20;

/// A size in bytes as text (`1,4 GB`, `220 MB`).
pub fn bytes_text(bytes: u64) -> String {
    crate::apps::size_text(Some(bytes.div_ceil(1024)))
}

/// The result of a scan.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DiskReport {
    pub root: String,
    pub seconds: u64,
    pub tree: ScanTree,
    pub coverage: Coverage,
}

impl DiskReport {
    /// The report as text for the command line.
    pub fn to_text(&self) -> String {
        use std::fmt::Write;
        let mut out = format!(
            "{}: {} medidos en {} archivos ({} s)\n",
            self.root,
            bytes_text(self.tree.bytes()),
            self.tree.files(),
            self.seconds
        );
        if let Some(volume) = &self.coverage.volume {
            let _ = writeln!(
                out,
                "Disco: {} usados · {} libres",
                bytes_text(volume.used()),
                bytes_text(volume.free)
            );
        }
        let _ = writeln!(out, "{}\n", self.coverage.headline());
        let _ = writeln!(out, "Lo que más ocupa (sin repetir nada):");
        for part in self.tree.largest(SHOWN_PARTS) {
            let _ = writeln!(out, "{:>10}  {}", bytes_text(part.bytes), part.label());
        }
        for note in self.coverage.notes() {
            let _ = writeln!(out, "\n{note}");
        }
        out.trim_end().to_string()
    }
}

/// What the window knows of the scan.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum DiskState {
    /// Nothing has been asked: a scan is never started on its own.
    #[default]
    NotAsked,
    Scanning(DiskProgress),
    /// The person stopped it: a half scan is not shown.
    Cancelled,
    Done(Box<DiskReport>),
    Failed(String),
}

impl DiskState {
    pub fn is_scanning(&self) -> bool {
        matches!(self, Self::Scanning(_))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_report_has_the_totals_the_unexplained_part_and_the_largest_places() {
        let folder = |parent, name: &str, bytes: u64| RawFolder {
            parent,
            name: name.into(),
            bytes,
            files: 1,
        };
        let tree = ScanTree::build(
            vec![folder(None, r"C:\", 0), folder(Some(0), "Games", 3 << 30)],
            KEEP_FROM,
        );
        let coverage = Coverage {
            volume: Some(VolumeUse {
                total: 10 << 30,
                free: 5 << 30,
            }),
            measured: tree.bytes(),
            unreadable: vec![r"C:\x".into()],
            ..Coverage::default()
        };
        let text = DiskReport {
            root: r"C:\".into(),
            seconds: 7,
            tree,
            coverage,
        }
        .to_text();
        for wanted in [
            "3,0 GB medidos",
            "5,0 GB libres",
            "2,0 GB sin explicar",
            r"C:\Games",
        ] {
            assert!(text.contains(wanted), "{wanted}: {text}");
        }
    }
}
