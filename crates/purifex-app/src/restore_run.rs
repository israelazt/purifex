//! Putting things back off the thread of the window: Windows imports keys and tasks with
//! its own tools, which take a while. One at a time; the results are picked up by polling,
//! without waiting, and written in the log on the thread that owns it.

use std::sync::mpsc::{channel, Receiver, TryRecvError};

use crate::cleaning::{Cleaning, RestoreItem, RestoreJob, RestoreOutcome};

type Done = (RestoreItem, Result<(), String>);

struct Running {
    receive: Receiver<Done>,
    outcome: RestoreOutcome,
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
        std::thread::Builder::new()
            .name("restore".into())
            .spawn(move || {
                for step in steps {
                    let result = (step.run)();
                    // The window may be closed while it works: nobody listening is fine.
                    let _ = send.send((step.item, result));
                }
            })
            .map_err(|e| format!("no se pudo empezar a devolver: {e}"))?;
        self.running = Some(Running {
            receive,
            outcome: job.outcome,
        });
        Ok(())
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
