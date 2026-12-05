//! Starting an uninstall without freezing the window: the wizard opens at once on «Preparing»,
//! the safety nets are made on another thread and the uninstaller is started when they are ready.

use purifex_domain::ports::Resume;
use purifex_domain::safeguard::Started;
use purifex_domain::view::{Action, Confirm, Page, Preparing, Wizard};

use super::watching::Watch;
use super::Core;
use crate::services::UninstallPolled;

const CANNOT_FORCE: &str = "Sin permiso de administrador no se puede forzar: la entrada de esta app es de todo el equipo. No se ha cambiado nada.";
const WITHOUT_PERMISSION: &str = "Sin permiso de administrador no se puede hacer la copia de seguridad ni quitar los restos del sistema.";

impl Core {
    /// Asks to uninstall an app, saying instead why it cannot be if its uninstaller is gone.
    pub(super) fn ask_uninstall(&mut self, id: String) {
        let app = self.model.apps.iter().flatten().find(|a| a.id == id);
        self.model.uninstall_blocked =
            app.and_then(|app| self.services.check_uninstaller(app).err());
        self.model.uninstall_refused = false;
        self.ask(Confirm::Uninstall(id));
    }

    /// The whole way runs as an administrator, so the permission is asked for here, once:
    /// the program starts again with it and goes on by itself. If Windows is refused, the
    /// question stays and offers to uninstall without it.
    pub(super) fn uninstall_confirmed(&mut self, id: String) {
        // One that cannot be uninstalled is said without asking Windows for anything.
        let protected = self
            .model
            .apps
            .iter()
            .flatten()
            .any(|a| a.id == id && a.protection().is_some());
        if self.services.is_elevated() || protected || self.model.uninstall_blocked.is_some() {
            return self.uninstalled(&id);
        }
        match self
            .services
            .restart_elevated(&Resume::Uninstall(id.clone()))
        {
            Ok(()) => self.quit = true,
            Err(why) => {
                purifex_domain::log_error!("uninstall as administrator: {why}");
                self.model.error = Some(WITHOUT_PERMISSION.into());
                self.model.uninstall_refused = true;
                self.ask(Confirm::Uninstall(id));
            }
        }
    }

    pub(super) fn uninstalled_unelevated(&mut self, id: &str) {
        (self.model.confirm, self.model.error) = (None, None);
        self.uninstalled(id);
    }

    pub(super) fn ask_force_uninstall(&mut self, id: String) {
        // The forced one takes the place of what was said of the uninstaller.
        self.model.uninstall_blocked = None;
        self.ask(Confirm::ForceUninstall(id));
    }

    /// A forced uninstall of an app of the whole computer needs the permission too: it is
    /// asked for in the same way, and the program goes on by itself once it has it.
    pub(super) fn force_confirmed(&mut self, id: String) {
        let listed = self.model.apps.iter().flatten().find(|a| a.id == id);
        // A protected one is refused further on, without asking Windows for anything.
        let needs = listed.is_some_and(|a| a.entry_needs_admin() && a.protection().is_none());
        if !needs || self.services.is_elevated() {
            return self.force_uninstalled(&id);
        }
        match self.services.restart_elevated(&Resume::ForceUninstall(id)) {
            Ok(()) => self.quit = true,
            Err(why) => {
                purifex_domain::log_error!("forced uninstall as administrator: {why}");
                self.model.error = Some(CANNOT_FORCE.into());
            }
        }
    }

    /// How the program, started again as an administrator, goes on uninstalling the app the
    /// person already confirmed.
    pub fn resume_uninstall(&mut self, id: String) {
        self.resume_on(Page::Apps, Action::AskUninstall(id));
    }

    /// The same for a forced uninstall.
    pub fn resume_force_uninstall(&mut self, id: String) {
        self.resume_on(Page::Apps, Action::AskForceUninstall(id));
    }

    /// Asks again what was asked, on its page once that is read, and confirms it. Started
    /// without the permission it only asks: nothing is changed just because of how the
    /// program was started.
    pub(super) fn resume_on(&mut self, page: Page, question: Action) {
        self.apply(Action::Go(page));
        while self.needs_tick() {
            self.tick();
        }
        self.apply(question);
        if self.services.is_elevated() && self.model.uninstall_blocked.is_none() {
            self.apply(Action::Confirm);
        }
    }

    /// Uninstalls an app the window lists, after the person confirmed.
    pub(super) fn uninstalled(&mut self, id: &str) {
        self.start_removing_app(id, false);
    }

    /// Forces the removal of an app after the person confirmed: no uninstaller runs, and the
    /// safety nets are made off the window's thread, as for any other.
    pub(super) fn force_uninstalled(&mut self, id: &str) {
        self.start_removing_app(id, true);
    }

    fn start_removing_app(&mut self, id: &str, forced: bool) {
        if self.batch_running() {
            self.model.message = Some("Hay una desinstalación en lote en marcha.".into());
            return;
        }
        let Some(app) = self
            .model
            .apps
            .iter()
            .flatten()
            .find(|a| a.id == id)
            .cloned()
        else {
            self.model.error = Some("Esa app ya no está en la lista.".into());
            return;
        };
        let started = if forced {
            self.services.start_force_uninstall(&app)
        } else {
            self.services.start_uninstall(&app)
        };
        match started {
            Ok(()) => {
                (self.model.message, self.model.traces) = (None, None);
                self.model.traces_open = false;
                // A retry takes the place of the uninstall that was being waited for.
                (self.watching, self.model.waiting) = (None, false);
                self.model.wizard = Some(Wizard::new(app.name.clone()));
                self.model.preparing = Some(Preparing {
                    app: app.name,
                    done: Vec::new(),
                    forced,
                });
                self.pending = true;
            }
            Err(error) => self.model.error = Some(error),
        }
    }

    /// Picks up the preparation if it has moved. It never waits. Returns whether the model changed.
    pub(super) fn poll_preparing(&mut self) -> bool {
        if self.model.preparing.is_none() {
            return false;
        }
        match self.services.poll_uninstall() {
            UninstallPolled::Working(done) => {
                let Some(preparing) = self.model.preparing.as_mut() else {
                    return false;
                };
                let changed = preparing.done != done;
                preparing.done = done;
                changed
            }
            UninstallPolled::Done(Ok(started)) => {
                let forced = self.model.preparing.take().is_some_and(|p| p.forced);
                if self.batch_preparing.take().is_some() {
                    self.batch_uninstaller_started(*started);
                    return true;
                }
                match forced {
                    true => self.forced_out(&started),
                    false => self.uninstaller_started(&started),
                }
                true
            }
            UninstallPolled::Done(Err(error)) => {
                if self.batch_preparing.take().is_some() {
                    self.model.preparing = None;
                    self.batch_failed(error);
                    return true;
                }
                (self.model.preparing, self.model.wizard) = (None, None);
                self.model.error = Some(error);
                true
            }
            UninstallPolled::Idle => {
                self.batch_preparing = None;
                self.model.preparing = None;
                true
            }
        }
    }

    /// The uninstaller is open: from now on Purifex waits for the app to disappear.
    fn uninstaller_started(&mut self, started: &Started) {
        let app = started.app.clone();
        self.model.message = Some(format!(
            "Se abrió el desinstalador de {}. Cuando termine, Purifex busca sus restos y te los muestra. {}",
            app.name,
            started.safeguards_text()
        ));
        self.model.uninstalled = Some(app.name.clone());
        // A window the person hid stays hidden.
        if self.model.wizard.is_some() {
            self.model.wizard = Some(Wizard::new(app.name.clone()));
        }
        self.model.waiting = true;
        // From now on the app is looked for now and then: when it is gone the uninstaller has
        // finished and its traces are looked for.
        self.watching = Some(Watch::new(app, started.running.clone()));
        self.pending = true;
    }
}
