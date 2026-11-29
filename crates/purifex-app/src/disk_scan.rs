//! The scan of a disk, on its own thread: it takes about a minute on a full disk, so the
//! window must keep answering. One scan at a time; how it goes is read by polling.

use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use purifex_domain::disk::{
    categorize, Coverage, DiskProgress, DiskReport, DiskState, DiskWalker, ScanTree, Volumes,
    WalkWatch, Walked, KEEP_FROM,
};

/// How often the progress is read again: the window asks 20 times a second and would draw
/// again each time the current folder changed.
const REFRESH: Duration = Duration::from_millis(if cfg!(test) { 0 } else { 250 });
/// How many of the biggest places are shown while it goes.
const PARTIAL_PARTS: usize = 10;

type Finished = Result<Option<Box<DiskReport>>, String>;

struct Running {
    result: Receiver<Finished>,
    watch: Arc<WalkWatch>,
    started: Instant,
    /// The progress last told, and when it was read.
    told: Option<(Instant, DiskProgress)>,
}

impl Running {
    fn progress(&mut self) -> DiskProgress {
        match &self.told {
            Some((at, told)) if at.elapsed() < REFRESH => told.clone(),
            _ => {
                let seconds = self.started.elapsed().as_secs();
                let now = self.watch.progress(PARTIAL_PARTS, seconds);
                self.told = Some((Instant::now(), now.clone()));
                now
            }
        }
    }
}

#[derive(Default)]
pub struct DiskScans {
    source: Option<(Arc<dyn DiskWalker>, Arc<dyn Volumes>)>,
    running: Option<Running>,
}

fn report(
    root: String,
    walked: Walked,
    volumes: &dyn Volumes,
    as_admin: bool,
) -> Result<DiskReport, String> {
    // Asked after the walk: the nearest to what was just read.
    let volume = volumes.use_of(&root)?;
    // Before the tree is trimmed: a category counts its small folders too.
    let categories = categorize(&walked.folders, &volumes.places());
    let tree = ScanTree::build(walked.folders, KEEP_FROM);
    let coverage = Coverage {
        volume,
        measured: tree.bytes(),
        unreadable: walked.unreadable,
        links: walked.links,
        cloud_only: walked.cloud_only,
        repeated_names: walked.repeated_names,
        repeated_bytes: walked.repeated_bytes,
        as_admin,
    };
    Ok(DiskReport {
        root,
        seconds: 0,
        tree,
        coverage,
        categories,
    })
}

impl DiskScans {
    pub fn new(walker: Arc<dyn DiskWalker>, volumes: Arc<dyn Volumes>) -> Self {
        Self {
            source: Some((walker, volumes)),
            running: None,
        }
    }

    /// Starts a scan of `root` (the disk of the system when not given), unless one is going.
    pub fn start(&mut self, root: Option<&str>, as_admin: bool) -> Result<(), String> {
        let (walker, volumes) = self
            .source
            .clone()
            .ok_or("Esta versión no sabe analizar el disco")?;
        if self.running.is_some() {
            return Ok(());
        }
        let root = root.map_or_else(|| volumes.system_root(), String::from);
        let watch = Arc::new(WalkWatch::default());
        let seen = watch.clone();
        let started = Instant::now();
        let (send, result) = channel();
        std::thread::Builder::new()
            .name("disk-scan".into())
            .spawn(move || {
                let finished = walker.walk(&root, &seen).and_then(|walked| {
                    walked
                        .map(|w| {
                            report(root, w, volumes.as_ref(), as_admin).map(|mut r| {
                                r.seconds = started.elapsed().as_secs();
                                Box::new(r)
                            })
                        })
                        .transpose()
                });
                // The window may be closed while it works: nobody listening is fine.
                let _ = send.send(finished);
            })
            .map_err(|e| format!("no se pudo iniciar el análisis: {e}"))?;
        self.running = Some(Running {
            result,
            watch,
            started,
            told: None,
        });
        Ok(())
    }

    /// Asks the scan that is going to stop; polling then says it was cancelled.
    pub fn cancel(&mut self) {
        if let Some(running) = &self.running {
            running.watch.cancel();
        }
    }

    /// How the scan goes, waiting up to `wait` for its end. `NotAsked` when none is going.
    pub fn poll(&mut self, wait: Duration) -> DiskState {
        let Some(running) = &mut self.running else {
            return DiskState::NotAsked;
        };
        let state = match running.result.recv_timeout(wait) {
            Err(RecvTimeoutError::Timeout) => return DiskState::Scanning(running.progress()),
            Ok(Ok(Some(report))) => DiskState::Done(report),
            Ok(Ok(None)) => DiskState::Cancelled,
            Ok(Err(why)) => DiskState::Failed(why),
            Err(RecvTimeoutError::Disconnected) => {
                DiskState::Failed("el análisis terminó sin resultado".into())
            }
        };
        self.running = None;
        state
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{FakeDisk, FakeVolumes};

    fn finished(scans: &mut DiskScans) -> DiskState {
        let end = Instant::now() + Duration::from_secs(5);
        loop {
            let state = scans.poll(Duration::from_millis(10));
            if !state.is_scanning() || Instant::now() > end {
                return state;
            }
        }
    }

    #[test]
    fn without_a_walker_it_says_so_instead_of_pretending() {
        let mut scans = DiskScans::default();
        assert!(scans
            .start(None, false)
            .unwrap_err()
            .contains("no sabe analizar"));
        assert_eq!(scans.poll(Duration::ZERO), DiskState::NotAsked);
    }

    #[test]
    fn the_disk_of_the_system_is_scanned_when_none_is_named_and_the_figures_come_together() {
        let walker = Arc::new(FakeDisk::default());
        let mut scans = DiskScans::new(walker.clone(), Arc::new(FakeVolumes));
        scans.start(None, true).unwrap();
        let DiskState::Done(report) = finished(&mut scans) else {
            panic!("not done")
        };
        assert_eq!(walker.asked(), [r"C:\"]);
        assert_eq!(report.tree.bytes(), FakeDisk::BYTES);
        assert_eq!(
            report.coverage.unexplained(),
            Some((FakeVolumes::USED - FakeDisk::BYTES) as i64)
        );
        assert_eq!(report.coverage.unreadable, ["x"]);
        assert!(report.coverage.as_admin);
        assert_eq!(scans.poll(Duration::ZERO), DiskState::NotAsked);
    }

    #[test]
    fn while_it_goes_it_tells_how_far_it_is_and_cancelling_shows_no_half_result() {
        let walker = Arc::new(FakeDisk::waiting());
        let mut scans = DiskScans::new(walker.clone(), Arc::new(FakeVolumes));
        scans.start(Some(r"D:\x"), false).unwrap();
        scans.start(Some(r"E:\"), false).unwrap();
        let state = scans.poll(Duration::from_millis(50));
        assert!(state.is_scanning(), "{state:?}");
        scans.cancel();
        assert_eq!(finished(&mut scans), DiskState::Cancelled);
        assert_eq!(walker.asked(), [r"D:\x"], "only one at a time");
    }

    #[test]
    fn a_walk_that_fails_says_why() {
        let walker = Arc::new(FakeDisk::failing("sin acceso"));
        let mut scans = DiskScans::new(walker, Arc::new(FakeVolumes));
        scans.start(None, false).unwrap();
        assert_eq!(finished(&mut scans), DiskState::Failed("sin acceso".into()));
    }
}
