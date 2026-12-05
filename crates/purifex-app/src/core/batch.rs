//! Uninstalling several apps one after the other: what is checked in the list, the queue, and
//! the summary. Each uninstaller is prepared, started and waited for like a single one, off the
//! window's thread; they share a restore point.

use purifex_domain::batch::{Batch, BatchEntry, BatchResult};
use purifex_domain::safeguard::Started;
use purifex_domain::view::{Confirm, Preparing};

use super::watching::Watch;
use super::Core;

impl Core {
    /// Whether a batch has an uninstaller running or apps waiting their turn.
    pub(super) fn batch_running(&self) -> bool {
        self.model.batch.as_ref().is_some_and(|b| !b.finished())
    }

    /// Checks or unchecks an app of the list. Only an app that may be uninstalled from here is
    /// checked: not a protected one, and not one that is not in the list.
    pub(super) fn toggle_mark(&mut self, id: String) {
        if let Some(at) = self.model.marked.iter().position(|m| *m == id) {
            self.model.marked.remove(at);
            return;
        }
        let allowed = self
            .model
            .apps
            .iter()
            .flatten()
            .any(|a| a.id == id && a.protection().is_none());
        if allowed {
            self.model.marked.push(id);
        }
    }

    /// The checked apps that are still in the list, in the order they were checked.
    fn marked_ids(&self) -> Vec<String> {
        let apps = self.model.apps.as_deref().unwrap_or_default();
        self.model
            .marked
            .iter()
            .filter(|id| {
                apps.iter()
                    .any(|a| a.id == **id && a.protection().is_none())
            })
            .cloned()
            .collect()
    }

    /// Asks to uninstall the checked apps.
    pub(super) fn ask_uninstall_marked(&mut self) {
        if self.batch_running() {
            self.model.message = Some("Ya hay una desinstalación en lote en marcha.".into());
        } else if self.marked_ids().is_empty() {
            self.model.message = Some("No hay ninguna app marcada.".into());
        } else {
            self.ask(Confirm::UninstallMarked);
        }
    }

    /// After the person confirmed: the first app of the queue is prepared.
    pub(super) fn batch_started(&mut self) {
        let ids = self.marked_ids();
        if ids.is_empty() || self.batch_running() {
            return;
        }
        self.model.marked.clear();
        self.model.batch = Some(Batch::new(ids, None));
        (self.model.traces, self.model.traces_open) = (None, false);
        self.start_next();
    }

    /// Starts preparing the next app of the queue; one that cannot be is noted and the next
    /// one is tried. When none is left the batch ends.
    fn start_next(&mut self) {
        loop {
            let Some(batch) = self.model.batch.as_mut() else {
                return;
            };
            if batch.queue.is_empty() || batch.cancelled {
                return self.batch_ended();
            }
            // No uninstaller opens while things go back: `resume_batch` does it afterwards.
            if self.model.restoring.is_some() {
                self.pending = true;
                return;
            }
            let id = batch.queue.remove(0);
            match self.prepare_listed(&id) {
                Ok(name) => {
                    if let Some(batch) = self.model.batch.as_mut() {
                        batch.current = Some(name.clone());
                    }
                    self.model.preparing = Some(Preparing {
                        app: name,
                        done: Vec::new(),
                        forced: false,
                    });
                    self.batch_preparing = Some(id);
                    self.pending = true;
                    return;
                }
                Err(why) => {
                    let name = self.name_of(&id);
                    self.note(name, BatchResult::Failed(why));
                }
            }
        }
    }

    /// Whether the batch has apps left and none under way: it waits for the putting back.
    pub(super) fn batch_held(&self) -> bool {
        self.batch_preparing.is_none()
            && self
                .model
                .batch
                .as_ref()
                .is_some_and(|b| b.current.is_none() && !b.queue.is_empty() && !b.cancelled)
    }

    /// Goes on with a batch that was waiting, once nothing is going back. Returns whether the
    /// model changed.
    pub(super) fn resume_batch(&mut self) -> bool {
        if !self.batch_held() || self.model.restoring.is_some() {
            return false;
        }
        // Putting back a registration clears the list: the next app is looked up in it.
        if self.model.apps.is_none() {
            self.model.apps = self.services.apps().ok();
        }
        self.start_next();
        true
    }

    /// Starts preparing the listed app of this id; returns its name.
    fn prepare_listed(&mut self, id: &str) -> Result<String, String> {
        let app = self.model.apps.iter().flatten().find(|a| a.id == id);
        let app = app.cloned().ok_or("esa app ya no está en la lista")?;
        self.services.start_uninstall(&app)?;
        Ok(app.name)
    }

    /// The uninstaller of the app of the batch is open: it is waited for.
    pub(super) fn batch_uninstaller_started(&mut self, started: Started) {
        let said = started.restore_point.to_text();
        let Started { app, running, .. } = started;
        if let Some(batch) = self.model.batch.as_mut() {
            batch.safeguard = batch.safeguard.take().or(said);
        }
        self.model.message = Some(format!(
            "Se abrió el desinstalador de {}. Cuando termine sigue la siguiente app.",
            app.name
        ));
        self.model.waiting = true;
        self.watching = Some(Watch::new(app, running));
        self.pending = true;
    }

    /// The app of the batch could not be prepared or started: noted, and on to the next.
    pub(super) fn batch_failed(&mut self, why: String) {
        self.batch_step(BatchResult::Failed(why));
    }

    /// The name of an app of the list by its id (the id itself if it is not there).
    fn name_of(&self, id: &str) -> String {
        let apps = self.model.apps.iter().flatten();
        apps.clone()
            .find(|a| a.id == id)
            .map_or_else(|| id.to_string(), |a| a.name.clone())
    }

    fn note(&mut self, name: String, result: BatchResult) {
        if let Some(batch) = self.model.batch.as_mut() {
            batch.done.push(BatchEntry { name, result });
        }
    }

    /// The uninstaller that was running finished (or was given up): it is noted and the next one
    /// starts.
    pub(super) fn batch_step(&mut self, result: BatchResult) {
        let current = self.model.batch.as_mut().and_then(|b| b.current.take());
        if let Some(name) = current {
            self.note(name, result);
        }
        self.watching = None;
        self.model.waiting = false;
        self.start_next();
    }

    /// The person does not want to wait any more: what runs is left alone and no other starts.
    pub(super) fn batch_cancelled(&mut self) {
        let preparing = self.batch_preparing.take();
        if let Some(batch) = self.model.batch.as_mut() {
            batch.cancelled = true;
            if let Some(id) = &preparing {
                // Its uninstaller was never started: it is one more that did not begin.
                batch.current = None;
                batch.queue.insert(0, id.clone());
            }
        }
        if preparing.is_some() {
            self.services.cancel_uninstall();
            self.model.preparing = None;
        }
        self.batch_step(BatchResult::StillInstalled);
    }

    /// The queue is empty: the summary is shown and the apps are read again.
    fn batch_ended(&mut self) {
        self.watching = None;
        self.model.waiting = false;
        if let Some(batch) = &self.model.batch {
            let safeguard = batch.safeguard.as_deref().map(|s| format!(" {s}"));
            self.model.message = Some(format!(
                "{}{}",
                batch.summary(),
                safeguard.unwrap_or_default()
            ));
        }
        self.model.apps = None;
        self.expect_reading();
    }
}
