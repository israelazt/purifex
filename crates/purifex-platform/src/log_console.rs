//! The log of the program, for now to the standard error stream (the file on
//! disk comes with the interface).

use std::io::Write;

use purifex_domain::log::{set_sink, Level, LogSink};
use windows::Win32::System::Console::{FreeConsole, GetConsoleProcessList};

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
pub fn close_own_console() {
    let mut processes = [0u32; 2];
    // SAFETY: the call writes at most as many ids as the slice holds, and `FreeConsole`
    // takes nothing.
    unsafe {
        if GetConsoleProcessList(&mut processes) == 1 {
            let _ = FreeConsole();
        }
    }
}
