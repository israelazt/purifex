//! Moving the traces the window showed to the quarantine, a slice at a time: each tick moves what
//! fits in a few milliseconds and the progress is drawn, so the window never freezes.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use purifex_domain::app_traces::Trace;
use purifex_domain::view::{InUse, Removed, Removing, Wizard};

use super::Core;
use crate::cleaning::{RemovalStart, Removals};

/// How long one tick may spend moving traces.
const SLICE: Duration = Duration::from_millis(30);

/// A removal under way.
pub(super) struct RemovalQueue {
    app: String,
    queue: VecDeque<Trace>,
    start: RemovalStart,
    done: Removals,
    total: usize,
    bytes_total: u64,
}

impl Core {
    /// Starts moving the checked traces (by key) of the list that was shown.
    pub(super) fn begin_removal(&mut self, name: &str, keys: &[String]) {
        let queue: VecDeque<Trace> = self
            .model
            .traces
            .as_ref()
            .map(|report| report.listed())
            .unwrap_or_default()
            .into_iter()
            .filter(|t| keys.contains(&t.key()))
            .cloned()
            .collect();
        let start = match self.services.begin_removal(name) {
            Ok(start) => start,
            Err(error) => return self.model.error = Some(error),
        };
        let bytes_total = queue.iter().map(|t| t.bytes).sum();
        let total = queue.len();
        self.model.removing = Some(Removing {
            app: name.to_string(),
            done: 0,
            total,
            bytes_done: 0,
            bytes_total,
        });
        // The window of the way stays, now on its step of removing.
        self.model.traces_open = false;
        match &mut self.model.wizard {
            Some(wizard) => wizard.done = None,
            None => self.model.wizard = Some(Wizard::new(name)),
        }
        self.removing = Some(RemovalQueue {
            app: name.to_string(),
            queue,
            start,
            done: Removals::default(),
            total,
            bytes_total,
        });
        self.pending = true;
    }

    /// Moves traces until the slice is spent. Returns whether the model changed.
    pub(super) fn remove_some(&mut self) -> bool {
        let Some(mut work) = self.removing.take() else {
            return false;
        };
        let began = Instant::now();
        let mut failure = None;
        while let Some(trace) = work.queue.pop_front() {
            let RemovalQueue {
                app, start, done, ..
            } = &mut work;
            if let Err(error) = self.services.remove_trace(app, &trace, start, done) {
                failure = Some(error);
                break;
            }
            if began.elapsed() >= SLICE {
                break;
            }
        }
        if failure.is_none() && !work.queue.is_empty() {
            self.model.removing = Some(work.progress());
            self.removing = Some(work);
            return true;
        }
        self.model.removing = None;
        self.removal_finished(&work.app, &work.done, failure);
        true
    }

    /// Every trace was tried: what failed stays left alone, and the window says what happened.
    fn removal_finished(&mut self, name: &str, done: &Removals, failure: Option<String>) {
        // What failed now is added to what failed before for this app.
        for (t, why) in &done.failed {
            let key = t.key();
            self.model.stuck.retain(|(k, _)| *k != key);
            self.model.stuck.push((key, why.clone()));
        }
        self.model.in_use = (!done.in_use.is_empty()).then(|| InUse {
            app: name.to_string(),
            items: done.in_use.len(),
        });
        let all_dealt_with = done.failed.is_empty() && failure.is_none();
        if done.removed.is_empty() {
            return match all_dealt_with && !done.gone.is_empty() {
                true => self.already_gone(name),
                false => self.nothing_removed(name, done, failure),
            };
        }
        let listed = self.model.traces.as_ref().map(|r| r.listed().len());
        // With every trace listed gone, there is nothing left to offer a search for.
        if listed == Some(done.removed.len() + done.gone.len()) {
            self.model.uninstalled = None;
        }
        (self.model.traces_open, self.model.unchecked) = (false, Vec::new());
        self.removal_said(
            name,
            Removed {
                removed: done.removed.len(),
                failed: done.failed.len(),
                bytes: done.removed.iter().map(|e| e.trace.bytes).sum(),
            },
        );
        (self.model.traces, self.model.apps) = (None, None);
        self.model.error = failure;
        self.expect_reading();
    }

    /// Everything chosen had already gone (an installer that was still finishing): there is
    /// nothing left to offer.
    fn already_gone(&mut self, name: &str) {
        self.leftovers_dismissed();
        self.model.wizard = None;
        self.model.error = None;
        self.model.message = Some(format!(
            "Lo que quedaba de {name} ya no está: no había nada que quitar."
        ));
        self.model.apps = None;
        self.expect_reading();
    }

    /// Nothing could be removed: that is not an end. The list stays, as it was, with why.
    fn nothing_removed(&mut self, name: &str, done: &Removals, failure: Option<String>) {
        let why = failure.or_else(|| {
            let (_, why) = done.failed.first()?;
            Some(format!("No se pudo quitar ningún resto de {name}: {why}."))
        });
        self.model.error = why;
        self.model.message = None;
        self.model.traces_open = true;
        self.expect_reading();
    }
}

impl RemovalQueue {
    fn progress(&self) -> Removing {
        let tried = self.done.removed.len() + self.done.failed.len();
        let bytes_done = self.done.removed.iter().map(|e| e.trace.bytes).sum();
        Removing {
            app: self.app.clone(),
            done: tried,
            total: self.total,
            bytes_done,
            bytes_total: self.bytes_total,
        }
    }
}
