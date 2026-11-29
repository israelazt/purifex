//! What `vecina.exe`, the «uninstaller» of the neighbour (control C2), does: nothing but say
//! that it should never have been run. See `docs/TEST_APP_PLAN.md` T.6.

const WARNING: &str = "Fex Sonda Vecina es la app de control de las pruebas. Si estás viendo \
    esto, Purifex eligió la app equivocada: anótalo.";

/// Shows the warning and always fails: the neighbour stays installed.
pub fn warn() -> Result<(), String> {
    show(WARNING);
    Err(WARNING.into())
}

/// A box of Windows over everything. Declared here to keep the tool without dependencies.
#[cfg(windows)]
fn show(text: &str) {
    use std::ffi::c_void;

    const MB_ICONWARNING: u32 = 0x30;
    const MB_SETFOREGROUND: u32 = 0x1_0000;

    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(owner: *mut c_void, text: *const u16, caption: *const u16, kind: u32)
            -> i32;
    }

    let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() };
    let (text, caption) = (wide(text), wide("Fex Sonda Vecina"));
    // SAFETY: both strings end in zero and outlive the call, which returns when the box is
    // closed; a null owner is allowed.
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            caption.as_ptr(),
            MB_ICONWARNING | MB_SETFOREGROUND,
        );
    }
}

#[cfg(not(windows))]
fn show(_text: &str) {}
