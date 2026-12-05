//! The safety net taken before an uninstaller starts: a restore point of Windows. What
//! happened is told to the person, because without it the uninstall still goes on but the
//! system cannot be taken back as a whole.

use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::apps::InstalledApp;
use crate::date::Date;
use crate::ports::Running;

/// What came of asking Windows for a restore point.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RestorePointOutcome {
    /// Windows accepted the request.
    Requested,
    /// One asked for a little while ago covers this uninstall too: none was asked for.
    AlreadyTaken,
    /// It could not be made, and why (not an administrator, System Protection off...).
    Unavailable(String),
    /// This version does not ask for one.
    NotAsked,
}

impl RestorePointOutcome {
    /// The sentence that goes with the message of the uninstall, if there is one to say.
    pub fn to_text(&self) -> Option<String> {
        match self {
            Self::Requested => Some("Se pidió un punto de restauración a Windows.".into()),
            Self::AlreadyTaken => Some("Vale el punto de restauración pedido hace un rato.".into()),
            Self::Unavailable(why) => Some(format!("Sin punto de restauración: {why}.")),
            Self::NotAsked => None,
        }
    }
}

/// How long a restore point covers the uninstalls that follow it. Each one is a snapshot of
/// the disk that stops every program writing to it for a moment: they are not taken one by one.
pub const POINT_COVERS: Duration = Duration::from_secs(30 * 60);

/// The restore points asked for since the program started, and the apps they cover.
#[derive(Debug, Default)]
pub struct PointsTaken {
    last: Option<Duration>,
    apps: Vec<String>,
}

impl PointsTaken {
    /// Whether uninstalling `app` at `now` needs no new point: one was just taken, or the app
    /// already had its own (a retry: the way back is from before the first attempt).
    pub fn covers(&self, app: &str, now: Duration) -> bool {
        let recent = self
            .last
            .is_some_and(|at| now.saturating_sub(at) < POINT_COVERS);
        recent || self.apps.iter().any(|a| a == app)
    }

    /// A point was taken at `now`.
    pub fn taken(&mut self, now: Duration) {
        self.last = Some(now);
    }

    /// `app` was uninstalled under a point.
    pub fn used_by(&mut self, app: &str) {
        if !self.apps.iter().any(|a| a == app) {
            self.apps.push(app.to_string());
        }
    }
}

/// A copy of the registration of an app, taken before its uninstaller ran. Importing the file
/// registers the app again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupEntry {
    pub app: String,
    /// The registry key that was copied.
    pub key: String,
    /// The file with the copy (a `.reg`).
    pub registry_copy: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<Date>,
}

impl BackupEntry {
    pub fn to_line(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    pub fn from_line(line: &str) -> Result<Self, String> {
        serde_json::from_str(line).map_err(|e| e.to_string())
    }
}

/// An uninstaller that was started, and the safety net taken before it.
#[derive(Debug, Clone)]
pub struct Started {
    pub app: InstalledApp,
    /// The uninstaller that is open. `None` when none was started (a forced uninstall).
    pub running: Option<Arc<dyn Running>>,
    pub restore_point: RestorePointOutcome,
    /// Where the copy of the app's registration was saved, if it had one.
    pub registry_copy: Option<String>,
}

impl Started {
    /// What to add to the message of the uninstall: what was kept before it started.
    pub fn safeguards_text(&self) -> String {
        let copy = self
            .registry_copy
            .as_ref()
            .map(|path| format!("Copia del registro de la app: {path}."));
        [self.restore_point.to_text(), copy]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_point_covers_what_follows_for_a_while_and_every_retry_of_the_same_app() {
        let minute = Duration::from_secs(60);
        let mut points = PointsTaken::default();
        assert!(!points.covers("a", Duration::ZERO), "none yet");
        points.taken(minute);
        points.used_by("a");
        assert!(points.covers("b", minute * 20), "another app, soon after");
        assert!(!points.covers("b", minute * 31), "too long ago for another");
        assert!(points.covers("a", minute * 600), "a retry never asks again");
    }

    #[test]
    fn each_outcome_says_what_happened_and_not_asking_says_nothing() {
        assert!(RestorePointOutcome::AlreadyTaken
            .to_text()
            .unwrap()
            .contains("hace un rato"));
        let why = RestorePointOutcome::Unavailable("hace falta ser administrador".into());
        assert_eq!(
            why.to_text().unwrap(),
            "Sin punto de restauración: hace falta ser administrador."
        );
        assert_eq!(RestorePointOutcome::NotAsked.to_text(), None);
    }
}
