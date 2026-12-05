//! The whole path of the programs of Windows: Purifex names none of them alone, so Windows
//! never looks for one in the folder of Purifex or in the `PATH`.

use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use std::process::Command;

use purifex_domain::windows_tools::WindowsTool;
use windows::Win32::System::SystemInformation::GetSystemWindowsDirectoryW;

/// The folder of Windows, as Windows itself says it. The variables of the environment are
/// not asked: the user can change them.
fn windows_folder() -> PathBuf {
    let mut buffer = [0u16; 260];
    // SAFETY: the buffer is a live local and its length is passed with it.
    let length = unsafe { GetSystemWindowsDirectoryW(Some(&mut buffer)) } as usize;
    match buffer.get(..length) {
        Some(found) if !found.is_empty() => std::ffi::OsString::from_wide(found).into(),
        _ => PathBuf::from(r"C:\Windows"),
    }
}

pub(crate) fn path_of(tool: WindowsTool) -> PathBuf {
    windows_folder().join(tool.below_windows())
}

/// A command that runs `tool` of Windows.
pub(crate) fn command(tool: WindowsTool) -> Command {
    Command::new(path_of(tool))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_is_where_windows_keeps_it() {
        for tool in WindowsTool::ALL {
            let path = path_of(tool);
            assert!(path.is_absolute(), "{}", path.display());
            assert!(path.is_file(), "{}", path.display());
        }
    }
}
