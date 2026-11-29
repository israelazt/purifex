//! The kept scans on disk: `%LOCALAPPDATA%\Purifex\disk\scan-<seconds>.json`, one file
//! per scan, written whole to a temporary file and then renamed. Only files with that name
//! are ever removed.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use purifex_domain::disk::{DiskReport, DiskSnapshots, Snapshot, Stored, SNAPSHOTS_KEPT};
use purifex_domain::log_warn;

pub struct LocalDiskSnapshots {
    folder: Option<PathBuf>,
}

/// The time in the name of a kept scan; `None` for any other file.
fn time_of(path: &Path) -> Option<u64> {
    path.file_name()?
        .to_str()?
        .strip_prefix("scan-")?
        .strip_suffix(".json")?
        .parse()
        .ok()
}

/// The kept scans of a folder, the newest first.
fn kept(folder: &Path) -> Result<Vec<(u64, PathBuf)>, String> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("no se pudo leer {}: {e}", folder.display())),
    };
    let mut all: Vec<(u64, PathBuf)> = entries
        .flatten()
        .filter_map(|e| time_of(&e.path()).map(|time| (time, e.path())))
        .collect();
    all.sort_by_key(|(time, _)| std::cmp::Reverse(*time));
    Ok(all)
}

impl LocalDiskSnapshots {
    pub fn new() -> Self {
        let folder = std::env::var_os("LOCALAPPDATA")
            .map(|base| PathBuf::from(base).join("Purifex").join("disk"));
        Self { folder }
    }

    pub fn in_folder(folder: PathBuf) -> Self {
        Self {
            folder: Some(folder),
        }
    }

    fn folder(&self) -> Result<&Path, String> {
        self.folder
            .as_deref()
            .ok_or_else(|| "no se encuentra la carpeta de datos del usuario".to_string())
    }

    fn write(&self, snapshot: &Snapshot) -> Result<(), String> {
        let folder = self.folder()?;
        let failed =
            |e: std::io::Error| format!("no se pudo escribir en {}: {e}", folder.display());
        fs::create_dir_all(folder).map_err(failed)?;
        let path = folder.join(format!("scan-{}.json", snapshot.taken));
        let draft = path.with_extension("tmp");
        fs::write(&draft, snapshot.to_json()?).map_err(failed)?;
        fs::rename(&draft, &path).map_err(failed)?;
        for (_, old) in kept(folder)?.into_iter().skip(SNAPSHOTS_KEPT) {
            if let Err(e) = fs::remove_file(&old) {
                log_warn!("no se pudo quitar la foto vieja {}: {e}", old.display());
            }
        }
        Ok(())
    }
}

impl Default for LocalDiskSnapshots {
    fn default() -> Self {
        Self::new()
    }
}

impl DiskSnapshots for LocalDiskSnapshots {
    fn save(&self, report: &DiskReport) -> Result<(), String> {
        self.write(&Snapshot {
            taken: self.now(),
            report: report.clone(),
        })
    }

    fn latest(&self) -> Result<Stored, String> {
        let mut stored = Stored::default();
        for (_, path) in kept(self.folder()?)? {
            let read = fs::read_to_string(&path)
                .map_err(|e| e.to_string())
                .and_then(|text| Snapshot::from_json(&text));
            match read {
                Ok(snapshot) if snapshot.report.coverage.volume.is_some() => {
                    stored.snapshot = Some(snapshot);
                    break;
                }
                // A scan of a folder is kept, but it does not say what the disk holds.
                Ok(_) => {}
                Err(why) => {
                    log_warn!("foto ignorada {}: {why}", path.display());
                    stored.ignored += 1;
                }
            }
        }
        Ok(stored)
    }

    fn now(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs())
    }
}

#[cfg(test)]
mod tests {
    use purifex_domain::disk::{Coverage, ScanTree, VolumeUse};

    use super::*;

    fn report(whole_disk: bool, root: &str) -> DiskReport {
        DiskReport {
            root: root.into(),
            seconds: 1,
            tree: ScanTree::default(),
            coverage: Coverage {
                volume: whole_disk.then(VolumeUse::default),
                ..Coverage::default()
            },
            categories: Vec::new(),
        }
    }

    fn at(store: &LocalDiskSnapshots, taken: u64, report: DiskReport) {
        store.write(&Snapshot { taken, report }).unwrap();
    }

    #[test]
    fn the_latest_is_the_newest_readable_scan_of_a_whole_disk() {
        let folder = std::env::temp_dir().join(format!("purifex-snaps-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let store = LocalDiskSnapshots::in_folder(folder.clone());
        assert_eq!(store.latest(), Ok(Stored::default()), "no folder yet");

        at(&store, 10, report(true, "old"));
        at(&store, 20, report(true, "new"));
        at(&store, 30, report(false, "only a folder"));
        fs::write(folder.join("scan-40.json"), "{").unwrap();
        fs::write(folder.join("notes.txt"), "mine").unwrap();
        let latest = store.latest().unwrap();
        assert_eq!(latest.snapshot.unwrap().report.root, "new");
        assert_eq!(latest.ignored, 1);

        for taken in 100..130 {
            at(&store, taken, report(true, "many"));
        }
        assert_eq!(kept(&folder).unwrap().len(), SNAPSHOTS_KEPT);
        assert!(folder.join("notes.txt").exists(), "only its own files go");
        assert!(!folder.join("scan-10.json").exists());
        fs::remove_dir_all(&folder).unwrap();
    }
}
