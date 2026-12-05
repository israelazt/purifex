//! The window closes the console that Windows opens for it (from a shortcut, or restarting as
//! administrator). It must still be able to start programs after that: an uninstaller, `reg`,
//! `schtasks`. The test runs itself again in a console of its own, which `start` gives it.

#![cfg(windows)]

use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;

const RESULT: &str = "PURIFEX_OWN_CONSOLE_RESULT";
const NAME: &str = "after_closing_its_own_console_it_can_still_start_programs";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// In the new console: close it, start a program as the adapters do, and say how it went.
fn as_the_window(result: PathBuf) {
    purifex_platform::close_own_console();
    let started = Command::new("cmd")
        .raw_arg("/C \"exit 0\"")
        .creation_flags(CREATE_NO_WINDOW)
        .status();
    let text = match started {
        Ok(status) if status.success() => "ok".to_string(),
        other => format!("{other:?}"),
    };
    std::fs::write(result, text).expect("write the result");
}

#[test]
fn after_closing_its_own_console_it_can_still_start_programs() {
    if let Some(result) = std::env::var_os(RESULT) {
        return as_the_window(result.into());
    }
    let result =
        std::env::temp_dir().join(format!("purifex-own-console-{}.txt", std::process::id()));
    let _ = std::fs::remove_file(&result);
    let me = std::env::current_exe().expect("this test");
    let status = Command::new("cmd")
        .raw_arg(format!(
            "/C start \"\" /min /wait \"{}\" --exact {NAME}",
            me.display()
        ))
        .env(RESULT, &result)
        .status()
        .expect("start itself in a console of its own");
    assert!(status.success(), "{status:?}");
    let said = std::fs::read_to_string(&result).expect("what the other run said");
    let _ = std::fs::remove_file(&result);
    assert_eq!(said, "ok");
}
