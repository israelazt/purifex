//! The window is closing with work going on. What the person confirmed and is quick to end is
//! finished, so the log says what really happened; what has not started is dropped. It never
//! goes on past [`CLOSE_LIMIT`]: a program must close when asked to. The limit is looked at
//! between one trace and the next: a trace that has started is finished.

use std::time::{Duration, Instant};

use purifex_domain::{log_info, log_warn};

use super::Core;

/// How long closing may wait for what is half done.
pub const CLOSE_LIMIT: Duration = Duration::from_secs(5);

impl Core {
    /// Called once the window is gone.
    pub fn close(&mut self) {
        self.close_within(CLOSE_LIMIT);
    }

    pub(super) fn close_within(&mut self, limit: Duration) {
        if self.model.preparing.take().is_some() {
            // Its uninstaller opens only on the thread of the window: nothing was started.
            self.services.cancel_uninstall();
            log_info!("closed while preparing an uninstall: its uninstaller was not started");
        }
        let began = Instant::now();
        while self.half_done() && began.elapsed() < limit {
            if !(self.remove_some() | self.poll_restore()) {
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        if self.removing.take().is_some() {
            log_warn!("closed before every trace was moved: the rest stay where they were");
        }
        self.stop_putting_back();
    }

    /// No other step starts. What has already gone back is written down now; the step that is
    /// running is looked for on the disk the next time Purifex opens.
    fn stop_putting_back(&mut self) {
        let Some(whose) = self.model.restoring.clone() else {
            return;
        };
        let left = self.services.stop_restore();
        self.poll_restore();
        log_warn!("closed while putting back {whose}: {left}");
    }

    fn half_done(&self) -> bool {
        self.removing.is_some() || self.model.restoring.is_some()
    }
}
