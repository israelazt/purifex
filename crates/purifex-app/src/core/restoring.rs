//! Putting back from the quarantine and from the copies of the registration. It runs off the
//! thread of the window; meanwhile nothing else that changes the computer starts.

use purifex_domain::view::Action;

use crate::cleaning::{RestoreAsk, RestoreOutcome};
use crate::services::RestorePolled;

use super::Core;

impl Core {
    /// Whether the action has to wait for what is being put back; says so if it does.
    pub(super) fn waits_for_restore(&mut self, action: &Action) -> bool {
        let waits = action.changes_the_computer() && self.model.restoring.is_some();
        if waits {
            self.model.error =
                Some("Espera: todavía se están devolviendo cosas a su sitio.".into());
        }
        waits
    }

    /// Puts back the traces of an app, its registration from a copy, or both.
    pub(super) fn restore_asked(&mut self, app: Option<String>, registry_copy: Option<String>) {
        self.model.error = None;
        if let Some(what) = self.something_half_done() {
            self.model.error = Some(format!("Espera: hay {what}."));
            return;
        }
        let whose = app.clone().unwrap_or_else(|| "la copia".into());
        let ask = RestoreAsk { app, registry_copy };
        match self.services.start_restore(&ask) {
            Ok(()) => {
                self.model.message = Some(format!("Devolviendo lo de {whose}…"));
                self.model.restoring = Some(whose);
                self.pending = true;
            }
            Err(error) => self.model.error = Some(error),
        }
    }

    /// What is under way that putting back would get in the way of: what goes back while an
    /// installer is watched would be written down as installed by it.
    fn something_half_done(&self) -> Option<&'static str> {
        if self.removing.is_some() {
            Some("un borrado en marcha")
        } else if self.batch_running() {
            Some("una desinstalación en lote en marcha")
        } else if self.model.preparing.is_some() {
            Some("una desinstalación preparándose")
        } else if self.model.waiting || self.watching.is_some() {
            Some("un desinstalador abierto")
        } else if self.model.monitoring.is_some() {
            Some("una instalación vigilada")
        } else {
            None
        }
    }

    /// Picks up what has gone back. It never waits. Returns whether the model changed.
    pub(super) fn poll_restore(&mut self) -> bool {
        if self.model.restoring.is_none() {
            return false;
        }
        let found = self.services.poll_restore();
        if matches!(found, RestorePolled::Working) {
            return false;
        }
        self.model.restoring = None;
        if let RestorePolled::Done(outcome) = found {
            self.restored(*outcome);
        }
        true
    }

    /// Says what each part did and reads again what changed.
    fn restored(&mut self, outcome: RestoreOutcome) {
        self.model.message = None;
        match (outcome.traces, outcome.registration) {
            (Some(traces), None) => self.traces_restored(traces),
            (None, Some(registration)) => self.registration_restored(registration),
            (traces, registration) => {
                let traces = match traces {
                    Some(Ok(report)) => report.to_text(),
                    Some(Err(why)) => format!("Restos: {why}."),
                    None => String::new(),
                };
                let registration = match registration {
                    Some(Ok(app)) => format!("{app} está registrada otra vez."),
                    Some(Err(why)) => format!("Registro: {why}."),
                    None => String::new(),
                };
                self.model.message = Some(format!("{traces} {registration}"));
                (self.model.quarantine, self.model.apps, self.model.backups) = (None, None, None);
            }
        }
        self.expect_reading();
    }

    fn traces_restored(
        &mut self,
        traces: Result<purifex_domain::quarantine::RestoreReport, String>,
    ) {
        match traces {
            Ok(report) => {
                self.model.message = Some(report.to_text());
                (self.model.startup, self.model.junk) = (None, None);
                (self.model.quarantine, self.model.startup_quick) = (None, None);
            }
            Err(error) => self.model.error = Some(error),
        }
    }

    fn registration_restored(&mut self, registration: Result<String, String>) {
        match registration {
            Ok(app) => {
                self.model.message = Some(format!(
                    "{app} está registrada otra vez: Windows la vuelve a listar. Si sus archivos siguen en el disco, ya puedes abrir su desinstalador."
                ));
                (self.model.apps, self.model.backups) = (None, None);
            }
            Err(error) => self.model.error = Some(error),
        }
    }
}
