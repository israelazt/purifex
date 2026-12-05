//! Putting things back off the thread of the window: Windows imports keys and tasks with
//! its own tools, which take a while. One at a time; the results are picked up by polling,
//! without waiting, and written in the log on the thread that owns it.

use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex, MutexGuard};

use crate::cleaning::{Cleaning, RestoreItem, RestoreJob, RestoreOutcome, RestoreStep};

type Done = (RestoreItem, Result<(), String>);

struct Running {
    receive: Receiver<Done>,
    outcome: RestoreOutcome,
    progress: Arc<Mutex<Progress>>,
}

/// Where the thread is. It looks and writes under the lock, so once `stop` has returned no
/// other step starts.
#[derive(Default)]
struct Progress {
    stop: bool,
    left: Left,
}

/// What was left when the putting back was stopped.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Left {
    /// The step that had started and had not ended.
    pub running: Option<String>,
    pub not_started: usize,
}

impl std::fmt::Display for Left {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let running = self.running.as_deref().unwrap_or("none");
        write!(
            f,
            "{} step(s) not started; running: {running}",
            self.not_started
        )
    }
}

fn locked(progress: &Mutex<Progress>) -> MutexGuard<'_, Progress> {
    // Nothing panics while it holds this lock; if it did, what it holds is still true.
    progress
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn label(item: &RestoreItem) -> String {
    match item {
        RestoreItem::Trace(entry) => format!("removal #{}", entry.seq),
        RestoreItem::Registration(entry) => format!("the registration of {}", entry.app),
    }
}

/// Runs the steps in order until they end or someone says stop.
fn run(steps: Vec<RestoreStep>, progress: &Mutex<Progress>, send: &Sender<Done>) {
    for step in steps {
        {
            let mut now = locked(progress);
            if now.stop {
                break;
            }
            now.left.not_started -= 1;
            now.left.running = Some(label(&step.item));
        }
        let result = (step.run)();
        locked(progress).left.running = None;
        // The window may be closed while it works: nobody listening is fine.
        let _ = send.send((step.item, result));
    }
}

/// What a poll found.
pub enum Polled {
    Idle,
    Working,
    Done(Box<RestoreOutcome>),
}

#[derive(Default)]
pub struct RestoreRun {
    running: Option<Running>,
}

impl RestoreRun {
    pub fn start(&mut self, job: RestoreJob) -> Result<(), String> {
        if self.running.is_some() {
            return Err("todavía se están devolviendo cosas a su sitio".into());
        }
        let (send, receive) = channel();
        let steps = job.steps;
        let progress = Arc::new(Mutex::new(Progress::default()));
        locked(&progress).left.not_started = steps.len();
        let seen = progress.clone();
        std::thread::Builder::new()
            .name("restore".into())
            .spawn(move || run(steps, &seen, &send))
            .map_err(|e| format!("no se pudo empezar a devolver: {e}"))?;
        self.running = Some(Running {
            receive,
            outcome: job.outcome,
            progress,
        });
        Ok(())
    }

    /// No other step starts after this; the one that is running goes on by itself.
    pub fn stop(&self) -> Left {
        let Some(running) = &self.running else {
            return Left::default();
        };
        let mut now = locked(&running.progress);
        now.stop = true;
        now.left.clone()
    }

    /// Writes down what has gone back since the last poll. It never waits.
    pub fn poll(&mut self, cleaning: &mut Cleaning) -> Polled {
        let Some(running) = self.running.as_mut() else {
            return Polled::Idle;
        };
        loop {
            match running.receive.try_recv() {
                Ok((item, result)) => cleaning.record_restore(&mut running.outcome, &item, result),
                Err(TryRecvError::Empty) => return Polled::Working,
                Err(TryRecvError::Disconnected) => break,
            }
        }
        match self.running.take() {
            Some(done) => Polled::Done(Box::new(done.outcome)),
            None => Polled::Idle,
        }
    }
}
