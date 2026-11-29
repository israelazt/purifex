//! A scan kept for later: what the MCP server reads (it never scans) and what a later scan
//! will be compared with. The file says its version, so an old or newer one is not misread.

use serde::{Deserialize, Serialize};

use super::DiskReport;

/// The version of the format of a kept scan.
pub const SNAPSHOT_FORMAT: u32 = 1;
/// How many scans are kept.
pub const SNAPSHOTS_KEPT: usize = 20;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    /// When it was taken, in seconds since 1970 (UTC).
    pub taken: u64,
    pub report: DiskReport,
}

#[derive(Serialize, Deserialize)]
struct Header {
    format: u32,
}

impl Snapshot {
    pub fn to_json(&self) -> Result<String, String> {
        let body = serde_json::json!({
            "format": SNAPSHOT_FORMAT,
            "taken": self.taken,
            "report": self.report,
        });
        serde_json::to_string(&body).map_err(|e| format!("no se pudo escribir la foto: {e}"))
    }

    pub fn from_json(text: &str) -> Result<Self, String> {
        let damaged = |e: serde_json::Error| format!("foto dañada: {e}");
        let header: Header = serde_json::from_str(text).map_err(damaged)?;
        if header.format != SNAPSHOT_FORMAT {
            return Err(format!(
                "foto de otra versión de Purifex (formato {})",
                header.format
            ));
        }
        serde_json::from_str(text).map_err(damaged)
    }
}

/// How long ago something was, in words.
pub fn age_text(taken: u64, now: u64) -> String {
    let seconds = now.saturating_sub(taken);
    let (count, one, many) = match seconds {
        0..60 => return "hace menos de un minuto".into(),
        60..3600 => (seconds / 60, "minuto", "minutos"),
        3600..86_400 => (seconds / 3600, "hora", "horas"),
        _ => (seconds / 86_400, "día", "días"),
    };
    format!("hace {count} {}", if count == 1 { one } else { many })
}

/// The last scan of a whole disk that could be read, and how many files before it could not.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Stored {
    pub snapshot: Option<Snapshot>,
    pub ignored: usize,
}

/// Where scans are kept.
pub trait DiskSnapshots: Send + Sync {
    /// Keeps this scan, dated now, and lets go of the oldest beyond [`SNAPSHOTS_KEPT`].
    fn save(&self, report: &DiskReport) -> Result<(), String>;
    /// The newest scan of a whole disk: one of a folder does not say what the disk holds.
    fn latest(&self) -> Result<Stored, String>;
    /// The time now, in the same seconds as `Snapshot::taken`.
    fn now(&self) -> u64;
}

#[cfg(test)]
mod tests {
    use super::super::{Coverage, RawFolder, ScanTree};
    use super::*;

    fn snapshot() -> Snapshot {
        let folder = RawFolder {
            name: r"C:\".into(),
            bytes: 5,
            files: 1,
            ..RawFolder::default()
        };
        Snapshot {
            taken: 100,
            report: DiskReport {
                root: r"C:\".into(),
                seconds: 3,
                tree: ScanTree::build(vec![folder], 0),
                coverage: Coverage {
                    measured: 5,
                    unreadable: vec!["x".into()],
                    ..Coverage::default()
                },
                categories: Vec::new(),
            },
        }
    }

    #[test]
    fn a_scan_comes_back_as_it_was_kept() {
        let kept = snapshot();
        assert_eq!(Snapshot::from_json(&kept.to_json().unwrap()), Ok(kept));
    }

    #[test]
    fn a_damaged_file_or_another_version_is_refused_with_the_reason() {
        assert!(Snapshot::from_json("{").unwrap_err().contains("dañada"));
        let newer = snapshot()
            .to_json()
            .unwrap()
            .replace("\"format\":1", "\"format\":9");
        let error = Snapshot::from_json(&newer).unwrap_err();
        assert!(error.contains("otra versión"), "{error}");
        assert!(Snapshot::from_json("{\"format\":1}").is_err());
    }

    #[test]
    fn the_age_is_said_in_the_biggest_whole_unit() {
        for (ago, words) in [
            (5, "hace menos de un minuto"),
            (60, "hace 1 minuto"),
            (7300, "hace 2 horas"),
            (172_800, "hace 2 días"),
        ] {
            assert_eq!(age_text(1000, 1000 + ago), words);
        }
    }
}
