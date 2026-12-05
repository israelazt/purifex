//! The quarantine: what is removed after an uninstall is moved, not deleted, to
//! `%LOCALAPPDATA%\Purifex\quarantine\<n>\`, and registry keys are exported to a
//! `.reg` file before they are deleted, so any removal can be put back. The log of
//! what was done is `cleanup.jsonl`, only ever added to.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use purifex_domain::app_traces::{Trace, TraceKind};
use purifex_domain::apps::InstalledApp;
use purifex_domain::cleanup_log::{CleanupEntry, ValueCopy};
use purifex_domain::path_list::VALUE;
use purifex_domain::ports::{CleanupStore, PutBack, ALREADY_GONE};
use purifex_domain::windows_tools::WindowsTool;

use super::finder::folder_size;

use super::{path_entries, registry_write, tasks};
use crate::system_tools;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct LocalCleanup {
    base: Option<PathBuf>,
    /// Deleting for good runs on a thread of its own.
    in_background: bool,
}

impl LocalCleanup {
    pub fn new() -> Self {
        Self {
            base: crate::data_dir::data_dir(),
            in_background: false,
        }
    }

    pub fn in_dir(base: PathBuf) -> Self {
        Self {
            base: Some(base),
            in_background: false,
        }
    }

    /// For the window: what is deleted for good leaves the quarantine at once and is erased
    /// on another thread. What a program closed too soon left behind is erased now.
    pub fn deleting_in_background(mut self) -> Self {
        self.in_background = true;
        if let Some(base) = &self.base {
            erase_later(base.join(DISCARDED));
        }
        self
    }

    /// Moves the folder of a removal out of the quarantine and erases it on another thread.
    fn discard(&self, folder: &Path, seq: u64) -> Result<(), String> {
        let bin = self.base()?.join(DISCARDED);
        fs::create_dir_all(&bin).map_err(|e| io_message(&e, "no se pudo borrar la copia"))?;
        let gone = bin.join(format!("{seq}-{}", std::process::id()));
        fs::rename(folder, &gone).map_err(|e| io_message(&e, "no se pudo borrar la copia"))?;
        erase_later(gone);
        Ok(())
    }

    /// Tells the open programs that a `PATH` changed. A window that hangs holds the answer
    /// back, so the window of Purifex does it on another thread.
    fn announce_path(&self, key: &str) {
        if !purifex_domain::path_list::is_environment(key) {
            return;
        }
        if self.in_background {
            std::thread::spawn(registry_write::announce_environment);
        } else {
            registry_write::announce_environment();
        }
    }

    fn base(&self) -> Result<&PathBuf, String> {
        self.base
            .as_ref()
            .ok_or_else(|| "no se encuentra la carpeta de datos del usuario".to_string())
    }

    fn log(&self) -> Result<PathBuf, String> {
        Ok(self.base()?.join("cleanup.jsonl"))
    }
}

impl Default for LocalCleanup {
    fn default() -> Self {
        Self::new()
    }
}

/// Where what is being erased waits, outside the quarantine.
const DISCARDED: &str = "discarded";

/// Erases a folder of the discarded ones on its own thread. What cannot be erased stays
/// there and is tried again the next time the window opens.
fn erase_later(folder: PathBuf) {
    let spawned = std::thread::Builder::new()
        .name("erase".into())
        .spawn(move || {
            if folder.exists() {
                if let Err(e) = remove_tree(&folder) {
                    purifex_domain::log_error!("erasing {}: {e}", folder.display());
                }
            }
        });
    if let Err(e) = spawned {
        purifex_domain::log_error!("no thread to erase: {e}");
    }
}

/// Deletes a folder with everything in it. A read-only file (something that came from a
/// program that marks its files so) is made writable first, once, if Windows refuses.
fn remove_tree(folder: &Path) -> std::io::Result<()> {
    match fs::remove_dir_all(folder) {
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            make_writable(folder);
            fs::remove_dir_all(folder)
        }
        other => other,
    }
}

fn make_writable(path: &Path) {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return;
    };
    if meta.file_type().is_symlink() {
        return; // never follow a link out of the quarantine
    }
    let mut permissions = meta.permissions();
    #[expect(
        clippy::permissions_set_readonly_false,
        reason = "on Windows this only clears the read-only attribute"
    )]
    permissions.set_readonly(false);
    let _ = fs::set_permissions(path, permissions);
    if meta.is_dir() {
        for entry in fs::read_dir(path).into_iter().flatten().flatten() {
            make_writable(&entry.path());
        }
    }
}

/// Runs `reg.exe` and says whether it succeeded.
pub(super) fn reg(args: &[&str]) -> Result<(), String> {
    let output = system_tools::command(WindowsTool::Reg)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("no se pudo ejecutar reg.exe: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        let text = String::from_utf8_lossy(&output.stderr);
        Err(format!("reg.exe: {}", text.trim()))
    }
}

/// What to tell the user of a file that could not be moved: a refusal of Windows to
/// touch a protected place needs an administrator; the rest is said as it is.
fn io_message(e: &std::io::Error, what: &str) -> String {
    if e.kind() == std::io::ErrorKind::PermissionDenied {
        "requiere administrador".into()
    } else {
        format!("{what} (¿está en uso o en otro disco?): {e}")
    }
}

fn last_part(location: &str) -> &str {
    location
        .rsplit(['\\', '/'])
        .find(|p| !p.is_empty())
        .unwrap_or("item")
}

/// Puts back what one removal took out, from its copy. It never overwrites.
fn put_back(entry: &CleanupEntry) -> Result<(), String> {
    match entry.trace.kind {
        TraceKind::Folder | TraceKind::File => {
            let target = Path::new(&entry.trace.location);
            if target.exists() {
                return Err("ya hay algo en ese lugar: no se sobrescribe".into());
            }
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            fs::rename(&entry.kept, target).map_err(|e| io_message(&e, "no se pudo devolver"))
        }
        TraceKind::RegistryKey => reg(&["import", &entry.kept]),
        TraceKind::Task => tasks::put_back(&entry.trace.location, &entry.kept),
        // Only the folder goes back: the rest of the list may have changed since.
        TraceKind::PathEntry => {
            let folder = entry.trace.value.as_deref();
            path_entries::put_back(&entry.trace.location, folder.ok_or("falta la carpeta")?)
        }
        TraceKind::RegistryValue => {
            let text = fs::read_to_string(&entry.kept)
                .map_err(|e| format!("no se pudo leer la copia del valor: {e}"))?;
            let copy = ValueCopy::from_json(&text)?;
            if registry_write::read_value_raw(&copy.key, &copy.name).is_ok() {
                return Err("ya hay un valor con ese nombre: no se sobrescribe".into());
            }
            let value = registry_write::RawValue {
                kind: copy.kind,
                data: copy.data()?,
            };
            registry_write::set_value_raw(&copy.key, &copy.name, &value).map_err(|e| e.message())
        }
    }
}

impl CleanupStore for LocalCleanup {
    fn remove(&mut self, trace: &Trace, seq: u64) -> Result<String, String> {
        let folder = self.base()?.join("quarantine").join(seq.to_string());
        fs::create_dir_all(&folder).map_err(|e| format!("no se pudo crear la cuarentena: {e}"))?;
        match trace.kind {
            TraceKind::Folder | TraceKind::File => {
                let from = Path::new(&trace.location);
                if !from.exists() {
                    return Err(ALREADY_GONE.into());
                }
                let kept = folder.join(last_part(&trace.location));
                fs::rename(from, &kept)
                    .map_err(|e| io_message(&e, "no se pudo mover a la cuarentena"))?;
                Ok(kept.to_string_lossy().into_owned())
            }
            TraceKind::RegistryKey => {
                let file = folder.join("clave.reg");
                let file_text = file.to_string_lossy().into_owned();
                // Export first: if the delete is refused (no permission) nothing changed.
                reg(&["export", &trace.location, &file_text, "/y"])?;
                registry_write::delete_key_tree(&trace.location).map_err(|e| e.message())?;
                Ok(file_text)
            }
            TraceKind::Task => {
                let file = folder.join("tarea.xml").to_string_lossy().into_owned();
                tasks::take_out(&trace.location, &file)?;
                Ok(file)
            }
            TraceKind::PathEntry => {
                let entry = trace.value.as_deref().ok_or("falta la carpeta del PATH")?;
                let file = folder.join("path.json");
                path_entries::take_out(&trace.location, entry, |raw| {
                    let copy = ValueCopy::new(&trace.location, VALUE, raw.kind, &raw.data);
                    fs::write(&file, copy.to_json())
                        .map_err(|e| format!("no se pudo guardar la copia del PATH: {e}"))
                })?;
                self.announce_path(&trace.location);
                Ok(file.to_string_lossy().into_owned())
            }
            TraceKind::RegistryValue => {
                let name = trace.value.as_deref().ok_or("falta el nombre del valor")?;
                let raw = registry_write::read_value_raw(&trace.location, name)
                    .map_err(|e| e.message())?;
                let copy = ValueCopy::new(&trace.location, name, raw.kind, &raw.data);
                let file = folder.join("valor.json");
                // The copy is on disk before the value is touched.
                fs::write(&file, copy.to_json())
                    .map_err(|e| format!("no se pudo guardar la copia del valor: {e}"))?;
                registry_write::delete_value(&trace.location, name).map_err(|e| e.message())?;
                Ok(file.to_string_lossy().into_owned())
            }
        }
    }

    fn is_locked(&self, trace: &Trace) -> bool {
        matches!(trace.kind, TraceKind::Folder | TraceKind::File)
            && super::locks::is_locked(Path::new(&trace.location))
    }

    fn delete_at_reboot(&mut self, trace: &Trace) -> Result<(), String> {
        match trace.kind {
            TraceKind::Folder | TraceKind::File => {
                super::reboot::schedule(Path::new(&trace.location))
            }
            _ => Err("solo los archivos y carpetas se pueden borrar al reiniciar".into()),
        }
    }

    fn restorer(&self) -> PutBack<CleanupEntry> {
        Arc::new(put_back)
    }

    fn settled_outside(&self, entry: &CleanupEntry) -> bool {
        let Ok(base) = self.base() else {
            return false;
        };
        let kept = Path::new(&entry.kept);
        // A copy noted somewhere else (the data folder moved) is not missing because it
        // went back. Nor is one that cannot even be looked at.
        kept.starts_with(base.join("quarantine").join(entry.seq.to_string()))
            && matches!(kept.try_exists(), Ok(false))
            && Path::new(&entry.trace.location).exists()
    }

    fn entries(&self) -> Result<Vec<CleanupEntry>, String> {
        let path = self.log()?;
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(format!("no se pudo leer {}: {e}", path.display())),
        };
        // Like the history of fixes: a damaged line is reported, because undoing relies on it.
        text.lines()
            .enumerate()
            .filter(|(_, l)| !l.trim().is_empty())
            .map(|(i, l)| {
                CleanupEntry::from_line(l).map_err(|e| {
                    format!("la línea {} de {} está dañada: {e}", i + 1, path.display())
                })
            })
            .collect()
    }

    fn remember(&mut self, app: &InstalledApp) -> Result<(), String> {
        let line = serde_line(app)?;
        self.add_line("uninstalled.jsonl", &line)
    }

    fn purge(&mut self, entry: &CleanupEntry) -> Result<u64, String> {
        let folder = self.base()?.join("quarantine").join(entry.seq.to_string());
        let kept = Path::new(&entry.kept);
        // Only what is inside this removal's own folder of the quarantine is ever deleted.
        let escapes = kept
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir));
        if escapes || !kept.starts_with(&folder) {
            return Err("la copia no está en la cuarentena: no se borra".into());
        }
        if !folder.exists() {
            return Ok(0);
        }
        if self.in_background {
            // Counting it again would take as long as erasing it: what was noted is said.
            self.discard(&folder, entry.seq)?;
            return Ok(entry.trace.bytes);
        }
        let bytes = folder_size(&folder);
        remove_tree(&folder).map_err(|e| io_message(&e, "no se pudo borrar la copia"))?;
        Ok(bytes)
    }

    fn quarantine_bytes(&self) -> Result<u64, String> {
        Ok(folder_size(&self.base()?.join("quarantine")))
    }

    fn remembered(&self) -> Result<Vec<InstalledApp>, String> {
        let path = self.base()?.join("uninstalled.jsonl");
        let text = fs::read_to_string(&path).unwrap_or_default();
        Ok(text
            .lines()
            .filter_map(|l| InstalledApp::from_line(l).ok())
            .collect())
    }

    fn append(&mut self, entry: &CleanupEntry) -> Result<(), String> {
        self.add_line("cleanup.jsonl", &entry.to_line())
    }
}

impl LocalCleanup {
    fn add_line(&self, file: &str, line: &str) -> Result<(), String> {
        let path = self.base()?.join(file);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .map_err(|e| format!("no se pudo abrir {}: {e}", path.display()))?;
        writeln!(file, "{line}").map_err(|e| e.to_string())
    }
}

fn serde_line(app: &InstalledApp) -> Result<String, String> {
    Ok(app.to_line())
}

#[cfg(test)]
mod tests {
    use purifex_domain::cleanup_log::CleanupState;

    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("purifex-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_moved_folder_counts_as_back_only_when_its_copy_left_and_its_place_is_taken() {
        let work = temp("settled");
        let place = work.join("App");
        fs::create_dir_all(&place).unwrap();
        let mut store = LocalCleanup::in_dir(work.join("Purifex"));
        let t = trace(TraceKind::Folder, &place.to_string_lossy());
        let removed = entry(1, t.clone(), store.remove(&t, 1).unwrap());
        assert!(!store.settled_outside(&removed), "still in the quarantine");
        store.restorer()(&removed).unwrap();
        assert!(store.settled_outside(&removed));
        fs::remove_dir_all(&place).unwrap();
        assert!(!store.settled_outside(&removed), "gone from both: not back");
        let _ = fs::remove_dir_all(&work);
    }

    #[test]
    fn a_copy_noted_outside_this_quarantine_never_counts_as_back() {
        let work = temp("moved");
        let place = work.join("App");
        fs::create_dir_all(&place).unwrap();
        let store = LocalCleanup::in_dir(work.join("Purifex"));
        let t = trace(TraceKind::Folder, &place.to_string_lossy());
        let elsewhere = work.join("Otra").join("quarantine").join("1").join("App");
        let moved = entry(1, t, elsewhere.to_string_lossy().into_owned());
        assert!(!store.settled_outside(&moved));
        let _ = fs::remove_dir_all(&work);
    }

    fn trace(kind: TraceKind, location: &str) -> Trace {
        Trace {
            kind,
            location: location.into(),
            bytes: 1,
            why: "test".into(),
            ..Default::default()
        }
    }

    fn entry(seq: u64, t: Trace, kept: String) -> CleanupEntry {
        CleanupEntry {
            seq,
            app: "Prueba".into(),
            trace: t,
            kept,
            state: CleanupState::Removed,
            ..Default::default()
        }
    }

    #[test]
    fn a_folder_goes_to_the_quarantine_with_its_content_and_comes_back_the_same() {
        let work = temp("q-folder");
        let app_data = work.join("AppData").join("PruebaApp");
        fs::create_dir_all(app_data.join("sub")).unwrap();
        fs::write(app_data.join("sub").join("save.dat"), b"partida").unwrap();
        let mut store = LocalCleanup::in_dir(work.join("Purifex"));
        let t = trace(TraceKind::Folder, &app_data.to_string_lossy());
        let kept = store.remove(&t, 1).unwrap();
        assert!(!app_data.exists(), "it is gone from its place");
        assert_eq!(
            fs::read(Path::new(&kept).join("sub").join("save.dat")).unwrap(),
            b"partida",
            "but kept whole"
        );
        store.restorer()(&entry(1, t, kept)).unwrap();
        assert_eq!(
            fs::read(app_data.join("sub").join("save.dat")).unwrap(),
            b"partida"
        );
        let _ = fs::remove_dir_all(&work);
    }

    #[test]
    fn restoring_never_overwrites_and_removing_what_is_gone_is_an_error() {
        let work = temp("q-guard");
        let place = work.join("Datos");
        fs::create_dir_all(&place).unwrap();
        let mut store = LocalCleanup::in_dir(work.join("Purifex"));
        let t = trace(TraceKind::Folder, &place.to_string_lossy());
        let kept = store.remove(&t, 1).unwrap();
        fs::create_dir_all(&place).unwrap(); // something new took the place
        let err = store.restorer()(&entry(1, t.clone(), kept)).unwrap_err();
        assert!(err.contains("no se sobrescribe"));
        assert!(store
            .remove(
                &trace(TraceKind::Folder, &work.join("nada").to_string_lossy()),
                2
            )
            .unwrap_err()
            .contains("ya no existe"));
        let _ = fs::remove_dir_all(&work);
    }

    #[test]
    fn a_registry_key_is_exported_then_deleted_and_importing_it_brings_it_back() {
        let work = temp("q-reg");
        let key = format!(r"HKCU\Software\PurifexTest{}", std::process::id());
        reg(&["add", &key, "/v", "Valor", "/d", "hola", "/f"]).unwrap();
        let mut store = LocalCleanup::in_dir(work.join("Purifex"));
        let t = trace(TraceKind::RegistryKey, &key);
        let kept = store.remove(&t, 1).unwrap();
        assert!(reg(&["query", &key]).is_err(), "the key is gone");
        assert!(Path::new(&kept).exists(), "with its copy");
        store.restorer()(&entry(1, t, kept)).unwrap();
        assert!(reg(&["query", &key, "/v", "Valor"]).is_ok(), "and back");
        reg(&["delete", &key, "/f"]).unwrap();
        let _ = fs::remove_dir_all(&work);
    }

    #[test]
    fn the_entry_of_an_app_goes_out_by_the_path_the_app_itself_gives_and_comes_back() {
        // What a forced uninstall removes. A made up entry of the user's own part.
        let app = InstalledApp {
            id: format!("HKCU:PurifexTestEntry{}", std::process::id()),
            name: "Prueba".into(),
            ..Default::default()
        };
        let key = app.registry_key().unwrap();
        reg(&["add", &key, "/v", "DisplayName", "/d", "Prueba", "/f"]).unwrap();
        let work = temp("q-entry");
        let mut store = LocalCleanup::in_dir(work.join("Purifex"));
        let t = trace(TraceKind::RegistryKey, &key);
        let removed = store.remove(&t, 1);
        let gone = reg(&["query", &key]).is_err();
        let back = removed.as_ref().map(|kept| {
            store.restorer()(&entry(1, t.clone(), kept.clone()))?;
            reg(&["query", &key, "/v", "DisplayName"])
        });
        let _ = reg(&["delete", &key, "/f"]);
        let _ = fs::remove_dir_all(&work);
        assert!(gone, "{removed:?}");
        assert_eq!(back, Ok(Ok(())));
    }

    fn value_trace(key: &str, name: &str) -> Trace {
        let mut t = trace(TraceKind::RegistryValue, key);
        t.value = Some(name.into());
        t
    }

    #[test]
    fn in_the_window_a_purge_leaves_the_quarantine_at_once_and_is_erased_apart() {
        let work = temp("q-later");
        let base = work.join("Purifex");
        let victim = work.join("resto");
        fs::create_dir_all(&victim).unwrap();
        fs::write(victim.join("a.bin"), b"abc").unwrap();
        let mut store = LocalCleanup::in_dir(base.clone()).deleting_in_background();
        let t = trace(TraceKind::Folder, &victim.to_string_lossy());
        let kept = store.remove(&t, 1).unwrap();
        assert_eq!(store.purge(&entry(1, t, kept)), Ok(1), "the size noted");
        assert!(!base.join("quarantine").join("1").exists(), "gone at once");
        let bin = base.join(DISCARDED);
        let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let left = || fs::read_dir(&bin).map_or(0, Iterator::count);
        while left() > 0 && std::time::Instant::now() < end {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert_eq!(left(), 0, "and erased");
        let _ = fs::remove_dir_all(&work);
    }

    #[test]
    fn a_refusal_of_windows_says_it_needs_an_administrator_and_other_errors_say_why() {
        use std::io::{Error, ErrorKind};
        let denied = Error::from(ErrorKind::PermissionDenied);
        assert_eq!(
            io_message(&denied, "no se pudo mover"),
            "requiere administrador"
        );
        let busy = Error::other("en uso");
        let text = io_message(&busy, "no se pudo mover");
        assert!(text.contains("no se pudo mover") && text.contains("en uso"));
    }

    #[test]
    fn a_registry_value_of_every_type_comes_back_exactly_and_its_neighbours_stay() {
        use registry_write::{delete_key_tree, read_value_raw, set_value_raw, RawValue};
        let work = temp("q-value");
        let key = format!(r"HKCU\Software\PurifexTest\valores_{}", std::process::id());
        let values = [
            ("sz", 1, RawValue::utf16_bytes(r"C:\Apps\X\x.exe ñ", 1)),
            ("expand", 2, RawValue::utf16_bytes(r"%ProgramFiles%\X", 1)),
            ("binary", 3, vec![0, 1, 2, 254, 255]),
            ("dword", 4, 0xDEADBEEFu32.to_le_bytes().to_vec()),
            ("multi", 7, RawValue::utf16_bytes("uno\0dos", 2)),
            ("empty", 3, vec![]),
            (
                "nombre con espacios \\ y raro",
                1,
                RawValue::utf16_bytes("x", 1),
            ),
        ];
        for (name, kind, data) in &values {
            let v = RawValue {
                kind: *kind,
                data: data.clone(),
            };
            set_value_raw(&key, name, &v).unwrap();
        }
        let neighbour = RawValue {
            kind: 1,
            data: RawValue::utf16_bytes("vecino", 1),
        };
        set_value_raw(&key, "vecino", &neighbour).unwrap();
        let mut store = LocalCleanup::in_dir(work.join("Purifex"));
        for (seq, (name, kind, data)) in values.iter().enumerate() {
            let t = value_trace(&key, name);
            let kept = store.remove(&t, seq as u64 + 1).unwrap();
            assert_eq!(
                read_value_raw(&key, name),
                Err(registry_write::RegError::NotFound)
            );
            assert!(kept.ends_with("valor.json"));
            store.restorer()(&entry(seq as u64 + 1, t, kept)).unwrap();
            let back = read_value_raw(&key, name).unwrap();
            assert_eq!((back.kind, &back.data), (*kind, data), "{name}");
        }
        assert_eq!(read_value_raw(&key, "vecino").unwrap(), neighbour);
        delete_key_tree(&key).unwrap();
        let _ = fs::remove_dir_all(&work);
    }

    #[test]
    fn a_value_is_never_overwritten_and_a_missing_one_is_an_error() {
        use registry_write::{delete_key_tree, set_value_raw, RawValue};
        let work = temp("q-value-guard");
        let key = format!(r"HKCU\Software\PurifexTest\guardas_{}", std::process::id());
        let v = RawValue {
            kind: 1,
            data: RawValue::utf16_bytes("a", 1),
        };
        set_value_raw(&key, "v", &v).unwrap();
        let mut store = LocalCleanup::in_dir(work.join("Purifex"));
        let t = value_trace(&key, "v");
        let kept = store.remove(&t, 1).unwrap();
        assert!(store.remove(&t, 2).unwrap_err().contains("ya no existe"));
        set_value_raw(
            &key,
            "v",
            &RawValue {
                kind: 1,
                data: RawValue::utf16_bytes("nuevo", 1),
            },
        )
        .unwrap();
        let err = store.restorer()(&entry(1, t, kept)).unwrap_err();
        assert!(err.contains("no se sobrescribe"));
        let no_name = trace(TraceKind::RegistryValue, &key);
        assert!(store.remove(&no_name, 3).is_err());
        delete_key_tree(&key).unwrap();
        let _ = fs::remove_dir_all(&work);
    }

    /// A folder moved to the quarantine as a removal, with a file of `size` bytes in it.
    fn quarantined(store: &mut LocalCleanup, work: &Path, seq: u64, size: usize) -> CleanupEntry {
        let place = work.join(format!("Datos{seq}"));
        fs::create_dir_all(&place).unwrap();
        fs::write(place.join("save.dat"), vec![7u8; size]).unwrap();
        let t = trace(TraceKind::Folder, &place.to_string_lossy());
        let kept = store.remove(&t, seq).unwrap();
        entry(seq, t, kept)
    }

    #[test]
    fn purging_deletes_the_copy_for_good_and_says_how_much_it_freed() {
        let work = temp("q-purge");
        let mut store = LocalCleanup::in_dir(work.join("Purifex"));
        let first = quarantined(&mut store, &work, 1, 5000);
        let second = quarantined(&mut store, &work, 2, 3000);
        assert_eq!(store.quarantine_bytes().unwrap(), 8000);
        assert_eq!(store.purge(&first).unwrap(), 5000);
        assert!(!Path::new(&first.kept).exists(), "the copy is gone");
        assert!(
            Path::new(&second.kept).exists(),
            "the other one is not touched"
        );
        assert_eq!(store.quarantine_bytes().unwrap(), 3000);
        assert_eq!(
            store.purge(&first).unwrap(),
            0,
            "already gone is not an error"
        );
        let _ = fs::remove_dir_all(&work);
    }

    #[test]
    fn only_what_is_inside_the_quarantine_is_ever_deleted() {
        let work = temp("q-purge-guard");
        let mut store = LocalCleanup::in_dir(work.join("Purifex"));
        let mine = quarantined(&mut store, &work, 1, 10);
        let outside = work.join("Precioso");
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("no-borrar.txt"), b"x").unwrap();
        let elsewhere = entry(
            1,
            mine.trace.clone(),
            outside.to_string_lossy().into_owned(),
        );
        assert!(store.purge(&elsewhere).unwrap_err().contains("no se borra"));
        let escape = format!(
            r"{}\..\..\Precioso",
            work.join("Purifex").join("quarantine").join("1").display()
        );
        let sneaky = entry(1, mine.trace.clone(), escape);
        assert!(store.purge(&sneaky).unwrap_err().contains("no se borra"));
        let other_removal = entry(2, mine.trace.clone(), mine.kept.clone());
        assert!(
            store.purge(&other_removal).is_err(),
            "a copy of another removal"
        );
        assert!(outside.join("no-borrar.txt").exists());
        assert!(Path::new(&mine.kept).exists());
        let _ = fs::remove_dir_all(&work);
    }

    #[test]
    fn a_read_only_file_in_the_copy_does_not_stop_it_from_being_deleted() {
        let work = temp("q-purge-readonly");
        let mut store = LocalCleanup::in_dir(work.join("Purifex"));
        let e = quarantined(&mut store, &work, 1, 100);
        let file = Path::new(&e.kept).join("save.dat");
        let mut permissions = fs::metadata(&file).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&file, permissions).unwrap();
        assert_eq!(store.purge(&e).unwrap(), 100);
        assert!(!Path::new(&e.kept).exists());
        let _ = fs::remove_dir_all(&work);
    }

    #[test]
    fn the_log_keeps_every_line_in_order_and_a_damaged_one_is_reported() {
        let work = temp("q-log");
        let mut store = LocalCleanup::in_dir(work.clone());
        assert_eq!(store.entries().unwrap(), vec![]);
        let t = trace(TraceKind::Folder, r"C:\x\y");
        store.append(&entry(1, t.clone(), "k".into())).unwrap();
        store.append(&entry(2, t, "k".into())).unwrap();
        assert_eq!(
            store
                .entries()
                .unwrap()
                .iter()
                .map(|e| e.seq)
                .collect::<Vec<_>>(),
            [1, 2]
        );
        let mut f = OpenOptions::new()
            .append(true)
            .open(work.join("cleanup.jsonl"))
            .unwrap();
        writeln!(f, "{{rota").unwrap();
        assert!(store.entries().unwrap_err().contains("dañada"));
        let _ = fs::remove_dir_all(&work);
    }
}
