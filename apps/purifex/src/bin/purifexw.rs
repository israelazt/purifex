//! The window of Purifex as a program without a console: what the Start menu opens.
//! With no arguments it is `purifex ui`; the restart as administrator passes its own.

#![forbid(unsafe_code)]
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
#[path = "../program.rs"]
mod program;

#[cfg(windows)]
fn main() {
    purifex_platform::harden_dll_search();
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        args.push("ui".to_string());
    }
    program::run(&args);
}

/// Purifex only has its system adapters for Windows so far.
#[cfg(not(windows))]
fn main() {
    purifex_domain::log_error!("Purifex does not have an adapter for this system yet.");
    std::process::exit(1);
}
