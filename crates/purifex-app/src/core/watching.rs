//! Waiting for an uninstaller started here: the app is looked for now and then. When it is gone
//! its traces are looked for; when the uninstaller ends and leaves it installed, the window says
//! so and keeps looking, because some uninstallers go on in a program of their own.

use std::sync::Arc;
use std::time::{Duration, Instant};

use purifex_domain::apps::InstalledApp;
use purifex_domain::batch::BatchResult;
use purifex_domain::ports::Running;

use super::Core;

/// How often the app is looked for while its uninstaller is running.
const WATCH_EVERY: Duration = if cfg!(test) {
    Duration::from_millis(10)
} else {
    Duration::from_millis(500)
};
/// How often the whole list is read instead, for an app whose own key cannot be asked: reading
/// it takes half a second, in which the window does not answer.
const LIST_EVERY: Duration = if cfg!(test) {
    Duration::from_millis(30)
} else {
    Duration::from_millis(1500)
};
/// How long the app may stay installed after its uninstaller ended before the window says so:
/// the entry can take a moment to go.
const CLOSED_GRACE: Duration = if cfg!(test) {
    Duration::from_millis(60)
} else {
    Duration::from_secs(10)
};
/// How long an uninstaller is waited for.
pub(super) const WATCH_FOR: Duration = Duration::from_secs(30 * 60);

/// The uninstall being waited for.
pub(super) struct Watch {
    pub(super) app: InstalledApp,
    running: Option<Arc<dyn Running>>,
    /// When the app was last looked for.
    pub(super) looked: Instant,
    pub(super) started: Instant,
    /// When the uninstaller was first seen to have ended.
    ended: Option<Instant>,
    /// It was already said that the app is still installed.
    said: bool,
}

impl Watch {
    pub(super) fn new(app: InstalledApp, running: Option<Arc<dyn Running>>) -> Self {
        let now = Instant::now();
        Self {
            app,
            running,
            looked: now,
            started: now,
            ended: None,
            said: false,
        }
    }

    /// Whether the uninstaller ended a while ago, the first time it is asked after that.
    fn left_it_installed(&mut self) -> bool {
        if self.said || !self.running.as_ref().is_some_and(|r| r.finished()) {
            return false;
        }
        let ended = *self.ended.get_or_insert_with(Instant::now);
        self.said = ended.elapsed() >= CLOSED_GRACE;
        self.said
    }
}

impl Core {
    /// The person does not want to wait any more: nothing else changes.
    pub(super) fn stop_waiting(&mut self) {
        if self.batch_running() {
            return self.batch_cancelled();
        }
        self.watching = None;
        self.model.waiting = false;
        self.expect_reading();
        self.model.message =
            Some("Dejé de esperar al desinstalador. Cuando termine, pulsa «Buscar restos».".into());
    }

    /// «Cancelar», after the uninstaller ended and left the app installed.
    pub(super) fn uninstall_given_up(&mut self, app: &str) {
        self.watching = None;
        self.model.waiting = false;
        self.model.uninstalled = None;
        self.model.message = Some(format!("{app} sigue instalada."));
        self.expect_reading();
    }

    /// While an uninstaller started here runs: looks for the app now and then, and when it is
    /// gone, remembers it and asks for its traces. Returns whether the model changed.
    pub(super) fn check_watch(&mut self) -> bool {
        let Some(watch) = &mut self.watching else {
            return false;
        };
        if watch.started.elapsed() > WATCH_FOR {
            return self.waited_too_long();
        }
        if watch.looked.elapsed() < WATCH_EVERY {
            return false;
        }
        watch.looked = Instant::now();
        let app = watch.app.clone();
        match self.services.app_still_registered(&app.id) {
            Ok(true) => return self.check_ended(),
            Ok(false) => {}
            // Only its list can tell, and it is slow: the next look waits longer.
            Err(_) => watch.looked = Instant::now() + (LIST_EVERY - WATCH_EVERY),
        }
        // The whole list is read once, when the app is gone (or when only it can tell).
        let Ok(now) = self.services.apps() else {
            return false;
        };
        if now.iter().any(|a| a.id == app.id) {
            return self.check_ended();
        }
        self.app_gone(app, now);
        true
    }

    fn waited_too_long(&mut self) -> bool {
        if self.batch_running() {
            self.batch_step(BatchResult::StillInstalled);
            return true;
        }
        let Some(watch) = self.watching.take() else {
            return false;
        };
        self.model.waiting = false;
        self.model.message = Some(format!(
            "{} sigue instalada después de esperar a su desinstalador. Si ya la desinstalaste, pulsa «Buscar restos».",
            watch.app.name
        ));
        true
    }

    /// The app is still there: says so once if its uninstaller ended a while ago. A batch is
    /// not interrupted: the person skips the app from its panel.
    fn check_ended(&mut self) -> bool {
        if self.batch_running() {
            return false;
        }
        let Some(watch) = &mut self.watching else {
            return false;
        };
        if !watch.left_it_installed() {
            return false;
        }
        let (name, id) = (watch.app.name.clone(), watch.app.id.clone());
        self.model.message = Some(format!(
            "El desinstalador de {name} se cerró y la app sigue instalada."
        ));
        // A window the person hid stays hidden.
        if let Some(wizard) = &mut self.model.wizard {
            wizard.left_installed = Some(id);
        }
        true
    }

    fn app_gone(&mut self, app: InstalledApp, now: Vec<InstalledApp>) {
        self.model.apps = Some(now);
        let _ = self.services.note_uninstalled(&app);
        if self.batch_running() {
            self.batch_step(BatchResult::Uninstalled);
            return;
        }
        self.watching = None;
        self.model.waiting = false;
        if let Some(wizard) = &mut self.model.wizard {
            wizard.left_installed = None;
        }
        self.model.uninstalled = Some(app.name.clone());
        self.model.traces = None;
        self.model.message = Some(format!(
            "{} ya se desinstaló. Estos son los restos que dejó.",
            app.name
        ));
        self.begin_finding(app.name);
    }
}
