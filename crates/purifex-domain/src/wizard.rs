//! The window that walks through getting rid of an app, as data.

/// What a removal did, in figures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Removed {
    pub removed: usize,
    pub failed: usize,
    /// The room what went to the quarantine takes: it is freed when the quarantine is emptied.
    pub bytes: u64,
}

/// The steps of getting rid of an app, shown in one window: uninstall, look for what it left,
/// remove it, done. Which step it is on is read from the rest of the model (an uninstaller being
/// waited for, a search going, a list of traces, a result), so it can never disagree with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wizard {
    pub app: String,
    /// What the removal did, once it was done: the last step.
    pub done: Option<Removed>,
    /// The id of the app, when its uninstaller ended and left it installed.
    pub left_installed: Option<String>,
}

impl Wizard {
    pub fn new(app: impl Into<String>) -> Self {
        Self {
            app: app.into(),
            done: None,
            left_installed: None,
        }
    }
}

/// An uninstall being prepared, before its uninstaller opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preparing {
    pub app: String,
    /// The parts already done.
    pub done: Vec<crate::prep_step::PrepStep>,
    /// Without its uninstaller.
    pub forced: bool,
}
