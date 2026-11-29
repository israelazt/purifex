//! The Disk page in the core: a scan is started only when the person asks, picked up while it
//! goes and kept until the next one.

use std::time::Duration;

use purifex_domain::disk::DiskState;

use super::Core;

impl Core {
    pub(super) fn disk_scan_asked(&mut self) {
        if self.model.disk.is_scanning() {
            return;
        }
        match self.services.start_disk_scan(None) {
            Ok(()) => {
                self.model.disk = DiskState::Scanning(Default::default());
                // What was being looked at belonged to the scan before.
                self.model.disk_nav = Default::default();
                self.pending = true;
            }
            Err(why) => self.model.disk = DiskState::Failed(why),
        }
    }

    pub(super) fn disk_scan_cancelled(&mut self) {
        self.services.cancel_disk_scan();
    }

    /// Opens a folder in the explorer. Only a folder that the scan on screen has: its path
    /// comes from what was read, never from what asked for it.
    pub(super) fn disk_folder_opened(&mut self, names: &[String]) {
        let DiskState::Done(report) = &self.model.disk else {
            return;
        };
        self.model.error = match report.tree.path_of(names) {
            Some(path) => self.services.open_folder(&path).err(),
            None => Some("esa carpeta no está en el análisis".into()),
        };
    }

    /// Picks up how the scan goes, without waiting. Returns whether it changed.
    pub(super) fn poll_disk(&mut self) -> bool {
        if !self.model.disk.is_scanning() {
            return false;
        }
        let now = self.services.poll_disk_scan(Duration::ZERO);
        let changed = now != self.model.disk;
        self.model.disk = now;
        changed
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Instant;

    use purifex_domain::disk::DiskBrowse;
    use purifex_domain::view::{Action, Page};

    use super::*;
    use crate::archive::Archive;
    use crate::recorder::Recorder;
    use crate::scanner::Scanner;
    use crate::services::App;
    use crate::testing::{
        FakeArchive, FakeClock, FakeDisk, FakeFile, FakeInventory, FakeSampler, FakeVolumes,
    };
    use crate::DiskScans;

    fn core(walker: FakeDisk) -> Core {
        let app = App::new(
            Scanner::new(FakeInventory::with(vec![]), FakeClock::ticking(1)),
            Recorder::new(
                FakeSampler::new(0, 1, true),
                FakeClock::ticking(0),
                FakeFile::default(),
            ),
            Archive::new(FakeArchive::default()),
        )
        .with_disk(DiskScans::new(Arc::new(walker), Arc::new(FakeVolumes)));
        let mut core = Core::new(Box::new(app));
        core.apply(Action::Go(Page::Disk));
        core
    }

    fn tick_while_scanning(core: &mut Core) {
        let end = Instant::now() + Duration::from_secs(5);
        while core.model().disk.is_scanning() && Instant::now() < end {
            core.tick();
            std::thread::yield_now();
        }
    }

    #[test]
    fn opening_the_page_scans_nothing_and_asking_brings_the_report() {
        let mut c = core(FakeDisk::default());
        c.tick();
        assert_eq!(c.model().disk, DiskState::NotAsked);
        c.apply(Action::ScanDisk);
        assert!(c.model().disk.is_scanning() && c.needs_tick());
        tick_while_scanning(&mut c);
        assert!(matches!(c.model().disk, DiskState::Done(_)));
        assert!(!c.needs_tick() && !c.model().busy);
    }

    #[test]
    fn the_result_is_browsed_and_only_its_folders_can_be_opened() {
        let mut c = core(FakeDisk::default());
        c.apply(Action::ScanDisk);
        tick_while_scanning(&mut c);
        let games = vec!["Games".to_string()];
        c.apply(Action::BrowseDisk(DiskBrowse::Into(games.clone())));
        assert_eq!(c.model().disk_nav.path, games);
        c.apply(Action::OpenDiskFolder(vec!["Windows".into()]));
        let error = c.model().error.as_deref().unwrap();
        assert!(error.contains("no está en el análisis"), "{error}");
        // A folder of the scan reaches the system, which here has no way to open it.
        c.apply(Action::OpenDiskFolder(games));
        let error = c.model().error.as_deref().unwrap();
        assert!(!error.contains("no está en el análisis"), "{error}");
        c.apply(Action::ScanDisk);
        assert_eq!(c.model().disk_nav, Default::default());
        tick_while_scanning(&mut c);
    }

    #[test]
    fn a_scan_goes_on_from_another_page_and_can_be_cancelled() {
        let mut c = core(FakeDisk::waiting());
        c.apply(Action::ScanDisk);
        c.apply(Action::Go(Page::Overview));
        c.tick();
        assert!(c.model().disk.is_scanning() && c.needs_tick() && !c.model().busy);
        c.apply(Action::CancelDiskScan);
        tick_while_scanning(&mut c);
        assert_eq!(c.model().disk, DiskState::Cancelled);
    }
}
