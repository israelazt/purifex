//! Whether an uninstaller that was started has ended, with every program it started. Many
//! uninstallers (the ones made with NSIS) copy themselves to the temporary folder, start the
//! copy and end at once: only a job, which its children join, tells when all of it is over.

use std::os::windows::io::{AsRawHandle, OwnedHandle};
use std::process::Child;
use std::sync::Mutex;

use purifex_domain::ports::Running;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectBasicAccountingInformation,
    JobObjectExtendedLimitInformation, QueryInformationJobObject, SetInformationJobObject,
    JOBOBJECT_BASIC_ACCOUNTING_INFORMATION, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JOB_OBJECT_LIMIT_BREAKAWAY_OK,
};
use windows::Win32::System::Threading::WaitForSingleObject;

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
    fn holding(process: HANDLE) -> windows::core::Result<Self> {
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
        // SAFETY: the caller keeps the process handle open.
        unsafe { AssignProcessToJobObject(job.0, process) }?;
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

/// The process that was started: one of the standard library, or one made with a token.
#[derive(Debug)]
enum First {
    Child(Mutex<Child>),
    Process(OwnedHandle),
}

impl First {
    fn ended(&self) -> bool {
        match self {
            First::Child(child) => child
                .lock()
                .is_ok_and(|mut child| matches!(child.try_wait(), Ok(Some(_)))),
            // SAFETY: the handle is open; waiting no time only asks.
            First::Process(process) => unsafe {
                WaitForSingleObject(HANDLE(process.as_raw_handle()), 0) == WAIT_OBJECT_0
            },
        }
    }
}

#[derive(Debug)]
pub(super) struct ProcessTree {
    first: First,
    job: Option<Job>,
}

impl ProcessTree {
    /// Follows a process just started. Without a job only the process itself is followed.
    pub(super) fn of(child: Child) -> Self {
        let job = job_of(HANDLE(child.as_raw_handle()));
        Self {
            first: First::Child(Mutex::new(child)),
            job,
        }
    }

    /// The same, of a process known only by its handle.
    pub(super) fn of_process(process: OwnedHandle) -> Self {
        let job = job_of(HANDLE(process.as_raw_handle()));
        Self {
            first: First::Process(process),
            job,
        }
    }
}

fn job_of(process: HANDLE) -> Option<Job> {
    Job::holding(process)
        .map_err(|e| purifex_domain::log_error!("job of the uninstaller: {e}"))
        .ok()
}

impl Running for ProcessTree {
    fn finished(&self) -> bool {
        self.first.ended() && self.job.as_ref().is_none_or(|job| job.alive() == Some(0))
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
        assert!(tree.first.ended(), "the first one ended");
        assert!(!tree.finished(), "the other one is still going");
        assert!(wait_for_end(&tree));
    }
}
