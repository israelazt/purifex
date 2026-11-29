//! Whether an uninstaller that was started has ended, with every program it started. Many
//! uninstallers (the ones made with NSIS) copy themselves to the temporary folder, start the
//! copy and end at once: only a job, which its children join, tells when all of it is over.

use std::os::windows::io::AsRawHandle;
use std::process::Child;
use std::sync::Mutex;

use purifex_domain::ports::Running;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectBasicAccountingInformation,
    JobObjectExtendedLimitInformation, QueryInformationJobObject, SetInformationJobObject,
    JOBOBJECT_BASIC_ACCOUNTING_INFORMATION, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JOB_OBJECT_LIMIT_BREAKAWAY_OK,
};

/// A job without limits: closing it does not end anything that is in it.
#[derive(Debug)]
struct Job(HANDLE);

// SAFETY: a job handle is not tied to the thread that made it.
unsafe impl Send for Job {}
// SAFETY: it is only asked about, which Windows allows from any thread.
unsafe impl Sync for Job {}

impl Drop for Job {
    fn drop(&mut self) {
        // SAFETY: the handle was made by `CreateJobObjectW` and is closed only here.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

impl Job {
    /// A job holding the process, and what it starts from now on.
    fn holding(child: &Child) -> windows::core::Result<Self> {
        // SAFETY: no security attributes and no name.
        let job = Self(unsafe { CreateJobObjectW(None, PCWSTR::null()) }?);
        // An uninstaller that asks to leave its job must still be able to start.
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_BREAKAWAY_OK;
        // SAFETY: `limits` is the structure of that class and its size is given.
        unsafe {
            SetInformationJobObject(
                job.0,
                JobObjectExtendedLimitInformation,
                std::ptr::from_ref(&limits).cast(),
                std::mem::size_of_val(&limits) as u32,
            )
        }?;
        // SAFETY: the handle of the child lives as long as `child`.
        unsafe { AssignProcessToJobObject(job.0, HANDLE(child.as_raw_handle())) }?;
        Ok(job)
    }

    /// How many of its processes are alive; `None` if Windows does not say.
    fn alive(&self) -> Option<u32> {
        let mut told = JOBOBJECT_BASIC_ACCOUNTING_INFORMATION::default();
        // SAFETY: `told` is the structure of that class and its size is given.
        unsafe {
            QueryInformationJobObject(
                Some(self.0),
                JobObjectBasicAccountingInformation,
                std::ptr::from_mut(&mut told).cast(),
                std::mem::size_of_val(&told) as u32,
                None,
            )
        }
        .ok()
        .map(|()| told.ActiveProcesses)
    }
}

#[derive(Debug)]
pub(super) struct ProcessTree {
    child: Mutex<Child>,
    job: Option<Job>,
}

impl ProcessTree {
    /// Follows a process just started. Without a job only the process itself is followed.
    pub(super) fn of(child: Child) -> Self {
        let job = Job::holding(&child)
            .map_err(|e| purifex_domain::log_error!("job of the uninstaller: {e}"))
            .ok();
        Self {
            child: Mutex::new(child),
            job,
        }
    }
}

impl Running for ProcessTree {
    fn finished(&self) -> bool {
        let ended = self
            .child
            .lock()
            .is_ok_and(|mut child| matches!(child.try_wait(), Ok(Some(_))));
        ended && self.job.as_ref().is_none_or(|job| job.alive() == Some(0))
    }
}

#[cfg(test)]
mod tests {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    use super::*;

    fn started(command: &str) -> ProcessTree {
        let child = Command::new("cmd")
            .raw_arg(format!("/C \"{command}\""))
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        ProcessTree::of(child)
    }

    fn wait_for_end(tree: &ProcessTree) -> bool {
        let end = Instant::now() + Duration::from_secs(20);
        while Instant::now() < end {
            if tree.finished() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        false
    }

    #[test]
    fn it_is_over_when_the_program_ends() {
        let tree = started("ping -n 3 127.0.0.1");
        assert!(!tree.finished());
        assert!(wait_for_end(&tree));
    }

    #[test]
    fn it_goes_on_while_a_program_it_started_is_alive() {
        // What NSIS does: the first program ends at once and another one carries on.
        let tree = started("start /b ping -n 5 127.0.0.1");
        std::thread::sleep(Duration::from_millis(1500));
        assert!(
            matches!(tree.child.lock().unwrap().try_wait(), Ok(Some(_))),
            "the first one ended"
        );
        assert!(!tree.finished(), "the other one is still going");
        assert!(wait_for_end(&tree));
    }
}
