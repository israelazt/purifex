//! The log of the program, for now to the standard error stream (the file on
//! disk comes with the interface).

use std::io::Write;

use purifex_domain::log::{set_sink, Level, LogSink};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Console::{
    FreeConsole, GetConsoleProcessList, SetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE,
    STD_OUTPUT_HANDLE,
};

struct Stderr;

impl LogSink for Stderr {
    fn write(&self, level: Level, message: &str) {
        let _ = writeln!(std::io::stderr(), "{:<5} {message}", level.label());
    }
}

/// Sends the log to the standard error stream.
pub fn install_stderr_log() {
    set_sink(Box::new(Stderr));
}

/// Closes the console that Windows opened only for this program (started from the Start
/// menu, or again as an administrator), so the window does not come with an empty one next
/// to it. A terminal the program was run from is shared with its shell and stays.
///
/// The standard handles are emptied too: they still named the console that is gone, and
/// every program started afterwards (an uninstaller, `reg`, `schtasks`) inherits them and
/// fails to start.
pub fn close_own_console() {
    let mut processes = [0u32; 2];
    // SAFETY: the call writes at most as many ids as the slice holds, `FreeConsole` takes
    // nothing, and an empty handle is a valid value of a standard handle.
    unsafe {
        if GetConsoleProcessList(&mut processes) == 1 && FreeConsole().is_ok() {
            for which in [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
                let _ = SetStdHandle(which, HANDLE::default());
            }
        }
    }
}
