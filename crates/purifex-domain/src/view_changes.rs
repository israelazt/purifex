//! Which of the actions of the window change the computer. Every one is named, without a
//! catch-all: a new action does not compile until someone says which kind it is.

use crate::view::Action;

impl Action {
    /// Whether carrying it out can change something of the computer. While things are being
    /// put back, none of these starts.
    pub fn changes_the_computer(&self) -> bool {
        use Action::*;
        match self {
            // `OpenRegistryKey` writes the last key of `regedit` before opening it.
            Confirm
            | CleanChecked(_)
            | RestoreApp(_)
            | RestoreAll(..)
            | RestoreBackup(_)
            | UninstallUnelevated(_)
            | RetryUninstall(_)
            | ToggleStartup(_)
            | MonitorStart
            | MonitorFinish
            | MonitorCancel
            | ImportLog
            | OpenRegistryKey(_) => true,
            // These read, look, choose, open or only ask: what they ask for comes back as
            // `Confirm`. `ExportLog` writes a new file in Documents and touches nothing else.
            Go(_) | Rescan | SearchUpdates | ScanDisk | CancelDiskScan | BrowseDisk(_)
            | OpenDiskFolder(_) | OpenPage(_) | AskUninstall(_) | FindTraces(_) | RefreshApps
            | StopWaiting | DismissLeftovers | ToggleTrace(_) | SelectTraces(_) | OpenTraces
            | CloseTraces | CloseWizard | AskEmptyQuarantine | AskRestartAsAdmin(_)
            | AskDeleteAtReboot(_) | AskCloseProcesses(_) | SetScanMode(_) | StartHunt
            | DropHunt | CloseHunt | AskCloseHunted | OpenHuntedFolder | SetFilter(_)
            | SetAppFilter(_) | ClearAppFilters | SetAppSort(_) | SetAppView(_)
            | AskDeleteBackup(_) | ToggleJunk(_) | AskCleanJunk | AskRemoveStartup(_)
            | OpenStartupFolder(_) | OpenLog(_) | ExportLog(_) | AskDeleteLog(_)
            | ToggleMark(_) | ClearMarks | AskUninstallMarked | CloseBatch
            | AskForceUninstall(_) | SelectApp(_) | OpenFolder(_) | OpenWebsite(_)
            | SetQuery(_) | SelectSession(_) | AskFix(_) | AskUndo(_) | CancelConfirm => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::Page;

    #[test]
    fn looking_around_changes_nothing_and_what_removes_or_puts_back_does() {
        for looking in [
            Action::Go(Page::Apps),
            Action::SetQuery("obs".into()),
            Action::SelectApp("a".into()),
            Action::AskUninstall("a".into()),
            Action::CancelConfirm,
        ] {
            assert!(!looking.changes_the_computer(), "{looking:?}");
        }
        for changing in [
            Action::Confirm,
            Action::CleanChecked("a".into()),
            Action::RestoreApp("a".into()),
            Action::RetryUninstall("a".into()),
            Action::UninstallUnelevated("a".into()),
            Action::ToggleStartup("a".into()),
            Action::MonitorStart,
            Action::ImportLog,
            Action::OpenRegistryKey("a".into()),
        ] {
            assert!(changing.changes_the_computer(), "{changing:?}");
        }
    }
}
