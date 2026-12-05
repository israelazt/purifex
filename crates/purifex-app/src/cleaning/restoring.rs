//! Putting back what the person asks for: everything of one app that is still in the
//! quarantine (what they mean by "undo"), its registration, or both. It is decided here and
//! done in steps that own what they need, so the window can run them off its own thread; each
//! result is written in the log as it arrives. Nothing is overwritten, and what cannot go
//! back is reported without stopping the rest.

use purifex_domain::cleanup_log::CleanupEntry;
use purifex_domain::quarantine::{open_removals_of, RestoreReport};
use purifex_domain::safeguard::BackupEntry;

use super::Cleaning;

/// What to put back: the traces of an app, a copy of its registration, or both.
#[derive(Debug, Clone, Default)]
pub struct RestoreAsk {
    pub app: Option<String>,
    pub registry_copy: Option<String>,
}

/// What a step puts back.
pub enum RestoreItem {
    Trace(Box<CleanupEntry>),
    Registration(Box<BackupEntry>),
}

/// One thing to put back, and how.
pub struct RestoreStep {
    pub item: RestoreItem,
    pub run: Box<dyn FnOnce() -> Result<(), String> + Send>,
}

/// What was done: `None` for a part that was not asked for.
#[derive(Debug, Clone, Default)]
pub struct RestoreOutcome {
    pub app: String,
    pub traces: Option<Result<RestoreReport, String>>,
    /// The app that was registered again.
    pub registration: Option<Result<String, String>>,
}

pub struct RestoreJob {
    pub steps: Vec<RestoreStep>,
    /// What is already known before running them (what cannot go back).
    pub outcome: RestoreOutcome,
}

impl Cleaning {
    /// Decides what goes back. It fails when the only thing asked for cannot even start.
    pub fn prepare_restore(&mut self, ask: &RestoreAsk) -> Result<RestoreJob, String> {
        let mut job = RestoreJob {
            steps: Vec::new(),
            outcome: RestoreOutcome {
                app: ask.app.clone().unwrap_or_default(),
                ..Default::default()
            },
        };
        if let Some(app) = &ask.app {
            match self.trace_steps(app, &mut job.steps) {
                Ok(report) => job.outcome.traces = Some(Ok(report)),
                Err(why) if ask.registry_copy.is_some() => job.outcome.traces = Some(Err(why)),
                Err(why) => return Err(why),
            }
        }
        if let Some(copy) = &ask.registry_copy {
            match self.registration_step(copy) {
                Ok((app, step)) => {
                    if ask.app.is_none() {
                        job.outcome.app = app;
                    }
                    job.steps.push(step);
                }
                Err(why) if ask.app.is_some() => job.outcome.registration = Some(Err(why)),
                Err(why) => return Err(why),
            }
        }
        Ok(job)
    }

    /// The step that registers an app again, and the name of that app.
    fn registration_step(&self, copy: &str) -> Result<(String, RestoreStep), String> {
        let (entry, put_back) = self.copy_to_restore(copy)?;
        let app = entry.app.clone();
        let item = RestoreItem::Registration(Box::new(entry.clone()));
        let run = Box::new(move || put_back(&entry));
        Ok((app, RestoreStep { item, run }))
    }

    /// A step for each removal of the app that can go back; the others are reported at once.
    fn trace_steps(
        &mut self,
        app: &str,
        steps: &mut Vec<RestoreStep>,
    ) -> Result<RestoreReport, String> {
        let seqs: Vec<u64> = open_removals_of(&self.store()?.entries()?, app)
            .iter()
            .map(|e| e.seq)
            .collect();
        if seqs.is_empty() {
            return Err(format!("la cuarentena no guarda restos de {app}"));
        }
        let mut report = RestoreReport {
            app: app.to_string(),
            ..Default::default()
        };
        for seq in seqs {
            match self.removal_to_restore(seq) {
                Ok(entry) => {
                    let put_back = self.store()?.restorer();
                    let item = RestoreItem::Trace(Box::new(entry.clone()));
                    let run = Box::new(move || put_back(&entry));
                    steps.push(RestoreStep { item, run });
                }
                Err(why) => report.failed.push((seq, why)),
            }
        }
        Ok(report)
    }

    /// Writes down what a step did and adds it to the outcome.
    pub fn record_restore(
        &mut self,
        outcome: &mut RestoreOutcome,
        item: &RestoreItem,
        result: Result<(), String>,
    ) {
        match item {
            RestoreItem::Trace(entry) => {
                let noted = result.and_then(|()| self.note_restored(entry));
                if let Some(Ok(report)) = &mut outcome.traces {
                    match noted {
                        Ok(_) => report.restored += 1,
                        Err(why) => report.failed.push((entry.seq, why)),
                    }
                }
            }
            RestoreItem::Registration(entry) => {
                outcome.registration = Some(result.map(|()| entry.app.clone()));
            }
        }
    }

    /// Registers an app again from a copy, on this thread.
    #[cfg(test)]
    pub(super) fn restore_copy(&mut self, registry_copy: &str) -> Result<BackupEntry, String> {
        let (entry, put_back) = self.copy_to_restore(registry_copy)?;
        put_back(&entry).map(|()| entry)
    }
}
