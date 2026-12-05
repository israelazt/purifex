//! Starting a program, from an elevated Purifex, with the rights the person has without the
//! permission: with the token of the desktop (Explorer). The apps installed for one person are
//! written down where any of their programs can write: what they name is not run as an
//! administrator.

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

use windows::core::{HRESULT, PCWSTR, PWSTR};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Security::{
    DuplicateTokenEx, SecurityImpersonation, TokenPrimary, TOKEN_ADJUST_DEFAULT,
    TOKEN_ADJUST_SESSIONID, TOKEN_ASSIGN_PRIMARY, TOKEN_DUPLICATE, TOKEN_QUERY,
};
use windows::Win32::System::Threading::{
    CreateProcessWithTokenW, OpenProcess, OpenProcessToken, CREATE_PROCESS_LOGON_FLAGS,
    PROCESS_CREATION_FLAGS, PROCESS_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION, STARTUPINFOW,
};
use windows::Win32::UI::WindowsAndMessaging::{GetShellWindow, GetWindowThreadProcessId};

/// `ERROR_ELEVATION_REQUIRED`: the program asks for the permission of an administrator itself.
const NEEDS_ELEVATION: HRESULT = HRESULT(0x8007_02E4_u32 as i32);

/// Starts `command_line` without the permission of an administrator; returns its process.
pub(super) fn start(command_line: &str) -> Result<OwnedHandle, String> {
    let token = desktop_token()?;
    let mut line: Vec<u16> = command_line.encode_utf16().chain(Some(0)).collect();
    let startup = STARTUPINFOW {
        cb: std::mem::size_of::<STARTUPINFOW>() as u32,
        ..Default::default()
    };
    let mut made = PROCESS_INFORMATION::default();
    // SAFETY: the token is open, `line` is a terminated buffer Windows may write in, and the
    // two structures live until the call returns.
    unsafe {
        CreateProcessWithTokenW(
            raw(&token),
            CREATE_PROCESS_LOGON_FLAGS(0),
            PCWSTR::null(),
            Some(PWSTR(line.as_mut_ptr())),
            PROCESS_CREATION_FLAGS(0),
            None,
            PCWSTR::null(),
            &startup,
            &mut made,
        )
    }
    .map_err(|e| {
        if e.code() == NEEDS_ELEVATION {
            "este desinstalador pide ser administrador y está registrado solo para tu usuario: \
             desinstálalo desde la Configuración de Windows"
                .to_string()
        } else {
            format!("no se pudo iniciar el desinstalador sin permisos de administrador: {e}")
        }
    })?;
    // The thread is not needed.
    drop(owned(made.hThread));
    Ok(owned(made.hProcess))
}

/// A copy of the token the desktop runs with, able to start a program.
fn desktop_token() -> Result<OwnedHandle, String> {
    let failed = |what: &str| format!("no se pudo usar la sesión del escritorio ({what})");
    // SAFETY: asks for a window; none gives a null handle.
    let shell = unsafe { GetShellWindow() };
    let mut id = 0u32;
    // SAFETY: `id` is a live local.
    unsafe { GetWindowThreadProcessId(shell, Some(&mut id)) };
    if id == 0 {
        return Err(failed("no hay escritorio"));
    }
    // SAFETY: `id` is a process id; the handle is owned below.
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id) }
        .map_err(|e| failed(&e.to_string()))?;
    let process = owned(process);
    let mut token = HANDLE::default();
    // SAFETY: the process is open and `token` receives a handle owned below.
    unsafe { OpenProcessToken(raw(&process), TOKEN_DUPLICATE, &mut token) }
        .map_err(|e| failed(&e.to_string()))?;
    let token = owned(token);
    let mut primary = HANDLE::default();
    let rights = TOKEN_ASSIGN_PRIMARY
        | TOKEN_DUPLICATE
        | TOKEN_QUERY
        | TOKEN_ADJUST_DEFAULT
        | TOKEN_ADJUST_SESSIONID;
    // SAFETY: the token is open and `primary` receives a handle owned below.
    unsafe {
        DuplicateTokenEx(
            raw(&token),
            rights,
            None,
            SecurityImpersonation,
            TokenPrimary,
            &mut primary,
        )
    }
    .map_err(|e| failed(&e.to_string()))?;
    Ok(owned(primary))
}

fn owned(handle: HANDLE) -> OwnedHandle {
    // SAFETY: each handle given here was just made by Windows and nobody else closes it.
    unsafe { OwnedHandle::from_raw_handle(handle.0) }
}

fn raw(handle: &OwnedHandle) -> HANDLE {
    HANDLE(handle.as_raw_handle())
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    /// Needs an elevated terminal: `cargo test -p purifex-platform
    /// what_it_starts_from_an_administrator -- --ignored`.
    #[test]
    #[ignore]
    fn what_it_starts_from_an_administrator_runs_without_the_permission() {
        let out = std::env::temp_dir().join(format!("purifex-person-{}.txt", std::process::id()));
        let _ = std::fs::remove_file(&out);
        start(&format!("cmd /C whoami /groups > \"{}\"", out.display())).unwrap();
        std::thread::sleep(Duration::from_secs(3));
        let said = std::fs::read_to_string(&out).unwrap_or_default();
        let _ = std::fs::remove_file(&out);
        // The medium level of integrity, not the high one of an administrator.
        assert!(said.contains("S-1-16-8192"), "{said}");
    }
}
