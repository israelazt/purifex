//! Where Windows looks for the libraries that are loaded after the program starts.

use windows::Win32::System::LibraryLoader::{
    SetDefaultDllDirectories, LOAD_LIBRARY_SEARCH_SYSTEM32,
};

/// From now on, a library asked for by its name alone is only looked for in `System32`:
/// not in the folder of Purifex nor in the `PATH`, where another program can put one. Call
/// it first thing.
pub fn harden_dll_search() {
    // SAFETY: a process-wide setting of Windows that takes only flags.
    if let Err(why) = unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) } {
        purifex_domain::log_warn!("the search of libraries could not be narrowed: {why}");
    }
}
