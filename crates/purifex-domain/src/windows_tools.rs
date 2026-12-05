//! The programs of Windows that Purifex, or an uninstaller, names without a path, and
//! when a program may be looked for. With permission, a bare name is searched first in
//! folders that any program of the user can write, so it never reaches that search.

use crate::uninstall_command::runs_as_the_person;

/// A program of Windows started by Purifex.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowsTool {
    Cmd,
    Reg,
    Schtasks,
    Pnputil,
    Msiexec,
    Rundll32,
    Powershell,
    Regedit,
    Regsvr32,
    Wscript,
    Cscript,
    Wusa,
}

impl WindowsTool {
    pub const ALL: [Self; 12] = [
        Self::Cmd,
        Self::Reg,
        Self::Schtasks,
        Self::Pnputil,
        Self::Msiexec,
        Self::Rundll32,
        Self::Powershell,
        Self::Regedit,
        Self::Regsvr32,
        Self::Wscript,
        Self::Cscript,
        Self::Wusa,
    ];

    /// Where it is, below the folder of Windows.
    pub fn below_windows(self) -> &'static str {
        match self {
            Self::Cmd => r"System32\cmd.exe",
            Self::Reg => r"System32\reg.exe",
            Self::Schtasks => r"System32\schtasks.exe",
            Self::Pnputil => r"System32\pnputil.exe",
            Self::Msiexec => r"System32\msiexec.exe",
            Self::Rundll32 => r"System32\rundll32.exe",
            Self::Powershell => r"System32\WindowsPowerShell\v1.0\powershell.exe",
            Self::Regedit => "regedit.exe",
            Self::Regsvr32 => r"System32\regsvr32.exe",
            Self::Wscript => r"System32\wscript.exe",
            Self::Cscript => r"System32\cscript.exe",
            Self::Wusa => r"System32\wusa.exe",
        }
    }

    /// The tool a program names, when it is named alone: with or without `.exe`, and no
    /// folder. A program given with a folder is the one it says.
    pub fn named(program: &str) -> Option<Self> {
        let name = program.to_ascii_lowercase();
        let name = name.strip_suffix(".exe").unwrap_or(&name);
        Self::ALL.into_iter().find(|tool| {
            let file = tool.below_windows().rsplit('\\').next().unwrap_or_default();
            file.strip_suffix(".exe") == Some(name)
        })
    }
}

/// Whether the program is given with its whole path: a drive or a share.
pub fn has_whole_path(program: &str) -> bool {
    let rest = program.get(1..3);
    rest == Some(":\\") || rest == Some(":/") || program.starts_with(r"\\")
}

/// Whether Purifex must refuse to start `program` for the app of this id: it would have to
/// be searched for, while Purifex has permission and keeps it for this uninstaller.
pub fn must_not_be_searched(app_id: &str, program: &str, elevated: bool) -> bool {
    elevated && !runs_as_the_person(app_id, elevated) && !has_whole_path(program)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tool_of_windows_named_alone_is_known_whatever_its_case() {
        for (program, tool) in [
            ("MsiExec.exe", WindowsTool::Msiexec),
            ("msiexec", WindowsTool::Msiexec),
            ("RunDll32", WindowsTool::Rundll32),
            ("powershell", WindowsTool::Powershell),
            ("PowerShell.EXE", WindowsTool::Powershell),
            ("cmd", WindowsTool::Cmd),
            ("regedit.exe", WindowsTool::Regedit),
        ] {
            assert_eq!(WindowsTool::named(program), Some(tool), "{program}");
        }
        for other in [
            r"C:\x\msiexec.exe",
            r".\cmd.exe",
            "winget",
            "notmsiexec",
            "cmd.bat",
            "",
        ] {
            assert_eq!(WindowsTool::named(other), None, "{other}");
        }
    }

    #[test]
    fn only_a_drive_or_a_share_makes_a_whole_path() {
        for whole in [r"C:\a\u.exe", "d:/a/u.exe", r"\\server\share\u.exe"] {
            assert!(has_whole_path(whole), "{whole}");
        }
        for partial in ["u.exe", r"a\u.exe", r".\u.exe", r"\u.exe", "C:u.exe", ""] {
            assert!(!has_whole_path(partial), "{partial}");
        }
    }

    #[test]
    fn with_permission_nothing_is_searched_for_unless_it_loses_the_permission() {
        assert!(must_not_be_searched("HKLM64:X", "u.exe", true));
        assert!(!must_not_be_searched("HKLM64:X", "u.exe", false));
        assert!(!must_not_be_searched("HKLM64:X", r"C:\u.exe", true));
        // An app of one person starts without the permission: Windows may look for it.
        assert!(!must_not_be_searched("HKCU:X", "u.exe", true));
    }
}
