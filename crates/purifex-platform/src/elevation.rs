//! Whether the program runs as an administrator, and how it asks to start again as one.
//! Purifex never runs elevated on its own: it asks only to do something the person chose
//! that needs it (removing an app or its traces, applying or undoing a fix), and Windows
//! shows its own question (UAC) before anything changes.

use std::path::{Path, PathBuf};

use purifex_domain::ports::{Elevation, Resume};
use windows::core::{w, HRESULT, HSTRING, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::Win32::UI::Shell::{ShellExecuteExW, SHELLEXECUTEINFOW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

/// `ERROR_CANCELLED`: the person answered no to the question of Windows.
const CANCELLED: HRESULT = HRESULT(0x8007_04C7_u32 as i32);

pub struct WindowsElevation;

/// The program of the window that has no console, beside the one running.
const WINDOW_PROGRAM: &str = "purifexw.exe";

/// What is started again as administrator: always a window, so the one without a console when
/// it is there, whichever of the two is running. (A console one flashes a black window.)
fn without_console(running: PathBuf, is_there: impl Fn(&Path) -> bool) -> PathBuf {
    let window = running.with_file_name(WINDOW_PROGRAM);
    if is_there(&window) {
        window
    } else {
        running
    }
}

impl Elevation for WindowsElevation {
    fn is_elevated(&self) -> bool {
        let mut token = HANDLE::default();
        // SAFETY: the pointer to the current process is a pseudo handle; `token` is a live
        // local that receives a handle which is closed before returning.
        unsafe {
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
                return false;
            }
            let mut elevation = TOKEN_ELEVATION::default();
            let mut returned = 0u32;
            let asked = GetTokenInformation(
                token,
                TokenElevation,
                Some(std::ptr::from_mut(&mut elevation).cast()),
                std::mem::size_of::<TOKEN_ELEVATION>() as u32,
                &mut returned,
            );
            let _ = CloseHandle(token);
            asked.is_ok() && elevation.TokenIsElevated != 0
        }
    }

    fn restart_elevated(&self, resume: &Resume) -> Result<(), String> {
        let exe =
            std::env::current_exe().map_err(|e| format!("no se encuentra el programa: {e}"))?;
        let exe = without_console(exe, |program| program.is_file());
        let file = HSTRING::from(exe.as_os_str());
        let parameters = HSTRING::from(resume_arguments(resume)?);
        let mut info = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            lpVerb: w!("runas"),
            lpFile: PCWSTR(file.as_ptr()),
            lpParameters: PCWSTR(parameters.as_ptr()),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        // SAFETY: `info` is fully initialised and the strings it points to outlive the call.
        unsafe { ShellExecuteExW(&mut info) }.map_err(|e| {
            if e.code() == CANCELLED {
                "no se dio el permiso de administrador: Purifex sigue como estaba".to_string()
            } else {
                format!("no se pudo reiniciar como administrador: {e}")
            }
        })
    }
}

/// The arguments of the new run: open the window on the apps page and go on with `resume`.
/// The name or id is quoted, and the ones that could break out of the quotes (a `"`, a
/// backslash, a control character) are refused instead of escaped.
fn resume_arguments(resume: &Resume) -> Result<String, String> {
    let (option, value, longest) = match resume {
        Resume::Nothing => return Ok("ui".to_string()),
        Resume::FindTraces(name) => ("--find-traces", name.clone(), 120),
        Resume::Uninstall(id) => ("--uninstall", id.clone(), 120),
        Resume::ForceUninstall(id) => ("--force-uninstall", id.clone(), 120),
        // A fix may name two devices.
        Resume::ApplyFix(id) => ("--apply-fix", id.clone(), 400),
        Resume::UndoFix(seq) => ("--undo-fix", seq.to_string(), 20),
    };
    let unsafe_value = value.is_empty()
        || value.chars().count() > longest
        || value
            .chars()
            .any(|c| c == '"' || c == '\\' || c.is_control());
    if unsafe_value {
        return Err("el nombre de la app no se puede pasar al reinicio".into());
    }
    Ok(format!("ui {option} \"{value}\""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_starts_again_without_a_console_from_either_program() {
        let beside = PathBuf::from(r"C:\P\purifexw.exe");
        for running in [r"C:\P\purifex.exe", r"C:\P\purifexw.exe"] {
            assert_eq!(without_console(running.into(), |_| true), beside);
        }
        let alone = PathBuf::from(r"C:\P\purifex.exe");
        assert_eq!(without_console(alone.clone(), |_| false), alone);
    }

    #[test]
    fn the_new_run_opens_the_window_going_on_with_what_was_asked() {
        let traces = |name: &str| resume_arguments(&Resume::FindTraces(name.into()));
        assert_eq!(resume_arguments(&Resume::Nothing).unwrap(), "ui");
        assert_eq!(
            traces("OBS Studio").unwrap(),
            r#"ui --find-traces "OBS Studio""#
        );
        assert!(traces("Kdenlive 26.08").is_ok());
        assert_eq!(
            resume_arguments(&Resume::Uninstall("HKLM64:Fex Sonda".into())).unwrap(),
            r#"ui --uninstall "HKLM64:Fex Sonda""#
        );
    }

    #[test]
    fn a_forced_uninstall_goes_on_with_its_own_order() {
        assert_eq!(
            resume_arguments(&Resume::ForceUninstall("HKLM64:Zed".into())).unwrap(),
            r#"ui --force-uninstall "HKLM64:Zed""#
        );
        assert!(resume_arguments(&Resume::ForceUninstall("a\"b".into())).is_err());
    }

    #[test]
    fn a_name_that_could_break_out_of_the_quotes_is_refused() {
        for bad in ["", "a\"b", "a\\", "x\ny", &"x".repeat(121)] {
            for resume in [
                Resume::FindTraces(bad.into()),
                Resume::Uninstall(bad.into()),
            ] {
                assert!(resume_arguments(&resume).is_err(), "{bad:?}");
            }
        }
    }

    #[test]
    fn the_program_can_tell_whether_it_runs_as_an_administrator() {
        // Either answer is right; what matters is that the question works.
        let first = WindowsElevation.is_elevated();
        assert_eq!(
            WindowsElevation.is_elevated(),
            first,
            "it does not change by asking"
        );
    }
}
