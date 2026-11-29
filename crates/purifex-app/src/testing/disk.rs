//! A disk made up for the tests.

use std::sync::Mutex;
use std::time::Duration;

use purifex_domain::disk::{
    DiskReport, DiskSnapshots, DiskWalker, Places, RawFolder, Snapshot, Stored, VolumeUse, Volumes,
    WalkWatch, Walked,
};

#[derive(Default)]
pub struct FakeDisk {
    asked: Mutex<Vec<String>>,
    /// The walk goes on until it is cancelled.
    waits: bool,
    failure: Option<String>,
}

impl FakeDisk {
    pub const BYTES: u64 = 3 << 30;

    pub fn waiting() -> Self {
        Self {
            waits: true,
            ..Self::default()
        }
    }

    pub fn failing(why: &str) -> Self {
        Self {
            failure: Some(why.into()),
            ..Self::default()
        }
    }

    /// The roots it was asked to walk.
    pub fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }
}

impl DiskWalker for FakeDisk {
    fn walk(&self, root: &str, watch: &WalkWatch) -> Result<Option<Walked>, String> {
        self.asked.lock().unwrap().push(root.into());
        if let Some(why) = &self.failure {
            return Err(why.clone());
        }
        // Waits to be cancelled, but never for ever: a broken test must end.
        for _ in 0..if self.waits { 5000 } else { 0 } {
            if watch.cancelled() {
                return Ok(None);
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        watch.add("Games", "Games", 2, Self::BYTES);
        let folder = |parent, name: &str, bytes| RawFolder {
            parent,
            name: name.into(),
            bytes,
            files: 1,
            marks: 0,
        };
        Ok(Some(Walked {
            folders: vec![folder(None, root, 0), folder(Some(0), "Games", Self::BYTES)],
            unreadable: vec!["x".into()],
            ..Walked::default()
        }))
    }
}

/// A volume of 10 GB with half of it used; only `C:\` is the root of one.
pub struct FakeVolumes;

impl FakeVolumes {
    pub const USED: u64 = 5 << 30;
}

impl Volumes for FakeVolumes {
    fn places(&self) -> Places {
        Places {
            system_root: r"C:\".into(),
            ..Places::default()
        }
    }

    fn system_root(&self) -> String {
        r"C:\".into()
    }

    fn use_of(&self, root: &str) -> Result<Option<VolumeUse>, String> {
        Ok((root == r"C:\").then_some(VolumeUse {
            total: 2 * Self::USED,
            free: Self::USED,
        }))
    }
}

/// Kept scans in memory.
#[derive(Default)]
pub struct FakeSnapshots {
    kept: Mutex<Vec<Snapshot>>,
    refusal: Option<String>,
}

impl FakeSnapshots {
    pub fn refusing(why: &str) -> Self {
        Self {
            refusal: Some(why.into()),
            ..Self::default()
        }
    }

    pub fn saved(&self) -> usize {
        self.kept.lock().unwrap().len()
    }
}

impl DiskSnapshots for FakeSnapshots {
    fn save(&self, report: &DiskReport) -> Result<(), String> {
        if let Some(why) = &self.refusal {
            return Err(why.clone());
        }
        self.kept.lock().unwrap().push(Snapshot {
            taken: 1000,
            report: report.clone(),
        });
        Ok(())
    }

    fn latest(&self) -> Result<Stored, String> {
        Ok(Stored {
            snapshot: self.kept.lock().unwrap().last().cloned(),
            ignored: 0,
        })
    }

    fn now(&self) -> u64 {
        8200
    }
}
