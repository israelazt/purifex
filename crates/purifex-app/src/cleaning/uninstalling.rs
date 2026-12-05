//! Uninstalling in three parts, so a window can run the slow one off its own thread: prepare
//! (quick), run (reads what the app registered and asks Windows for a restore point, which can
//! take a minute) and finish (keeps what was seen, copies the registration and starts the
//! uninstaller, in that order).

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use purifex_domain::apps::InstalledApp;
use purifex_domain::ports::{RestorePoints, SeedProbe};
use purifex_domain::prep_step::PrepStep;
use purifex_domain::safeguard::{PointsTaken, RestorePointOutcome, Started};

use super::{find, Cleaning};

/// What preparing an uninstall needs to run on another thread.
pub struct UninstallJob {
    app: InstalledApp,
    probe: Option<Arc<dyn SeedProbe>>,
    points: Option<Arc<dyn RestorePoints>>,
    shared: Arc<SharedPoint>,
    /// Without its uninstaller: its entry goes to the quarantine instead.
    forced: bool,
}

/// An app ready to be uninstalled: what was seen of it and what Windows said of the restore point.
pub struct Prepared {
    app: InstalledApp,
    restore_point: RestorePointOutcome,
    forced: bool,
}

impl UninstallJob {
    /// The slow part, saying when each part finishes.
    pub fn run(mut self, step: &dyn Fn(PrepStep)) -> Prepared {
        // Observed first: once the uninstaller finishes the system forgets the app, and its
        // folder and programs are gone.
        if let Some(probe) = &self.probe {
            self.app.observed = probe.observe(&self.app);
        }
        step(PrepStep::Registry);
        // The way back for the whole system goes before the uninstaller does anything.
        let restore_point = self.shared.for_app(self.points.as_deref(), &self.app);
        step(PrepStep::RestorePoint);
        Prepared {
            app: self.app,
            restore_point,
            forced: self.forced,
        }
    }
}

/// The restore point the uninstalls of this run share.
pub(super) struct SharedPoint {
    since: Instant,
    taken: Mutex<PointsTaken>,
}

impl Default for SharedPoint {
    fn default() -> Self {
        Self {
            since: Instant::now(),
            taken: Mutex::default(),
        }
    }
}

impl SharedPoint {
    /// Asks Windows for a point before `app` is uninstalled, unless one already covers it.
    /// One that could not be made covers nothing: the next uninstall tries again.
    fn for_app(
        &self,
        points: Option<&dyn RestorePoints>,
        app: &InstalledApp,
    ) -> RestorePointOutcome {
        let Some(points) = points else {
            return RestorePointOutcome::NotAsked;
        };
        let mut taken = self.taken.lock().unwrap_or_else(PoisonError::into_inner);
        let now = self.since.elapsed();
        if taken.covers(&app.id, now) {
            taken.used_by(&app.id);
            return RestorePointOutcome::AlreadyTaken;
        }
        match points.create(&format!("Purifex: antes de desinstalar {}", app.name)) {
            Ok(()) => {
                taken.taken(now);
                taken.used_by(&app.id);
                RestorePointOutcome::Requested
            }
            Err(refused) => RestorePointOutcome::Unavailable(refused),
        }
    }
}

impl Cleaning {
    /// Whether the uninstaller of the app can be started. It only looks.
    pub fn check_uninstaller(&self, app: &InstalledApp) -> Result<(), String> {
        match &self.launcher {
            Some(launcher) => launcher.check(app),
            None => Err("esta versión no sabe desinstalar".into()),
        }
    }

    /// The quick part: which app, whether it may be uninstalled and whether this can.
    pub fn prepare_uninstall(
        &self,
        apps: &[InstalledApp],
        query: &str,
    ) -> Result<UninstallJob, String> {
        let app = find(apps, query)?.clone();
        if let Some(why) = app.protection() {
            return Err(format!("{} no se desinstala desde aquí: {why}", app.name));
        }
        // Before anything else: no restore point for an uninstaller that cannot start.
        self.check_uninstaller(&app)?;
        Ok(self.job(app, false))
    }

    /// The job of an app already found to be one that may be removed.
    pub(super) fn job(&self, app: InstalledApp, forced: bool) -> UninstallJob {
        UninstallJob {
            app,
            probe: self.probe.clone(),
            points: self.restore_points.clone(),
            shared: self.shared_point.clone(),
            forced,
        }
    }

    /// Keeps what was seen of the app, copies its registration and starts its uninstaller (or,
    /// forced, takes its entry out).
    pub fn finish_uninstall(&mut self, prepared: Prepared) -> Result<Started, String> {
        let Prepared {
            app,
            restore_point,
            forced,
        } = prepared;
        self.store()?.remember(&app)?;
        let registry_copy = self.registry_copy_of(&app);
        let running = match &self.launcher {
            _ if forced => {
                self.remove_entry(&app)?;
                None
            }
            Some(launcher) => Some(launcher.launch(&app)?),
            None => None,
        };
        Ok(Started {
            app,
            running,
            restore_point,
            registry_copy,
        })
    }

    /// Starts the uninstaller of the app, all at once. Protected apps are refused.
    pub fn uninstall(&mut self, apps: &[InstalledApp], query: &str) -> Result<Started, String> {
        let job = self.prepare_uninstall(apps, query)?;
        let prepared = job.run(&|_| {});
        self.finish_uninstall(prepared)
    }
}
