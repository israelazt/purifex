//! Purifex: the program. It creates the real adapters, hands them to the
//! application and prints what it returns. The decisions are not here.
//! See `ARCHITECTURE.md`.

#[cfg(windows)]
#[path = "program.rs"]
mod program;

#[cfg(windows)]
fn main() {
    purifex_platform::harden_dll_search();
    let args: Vec<String> = std::env::args().skip(1).collect();
    program::run(&args);
}

/// Purifex only has its system adapters for Windows so far.
#[cfg(not(windows))]
fn main() {
    purifex_domain::log_error!("Purifex does not have an adapter for this system yet.");
    std::process::exit(1);
}
