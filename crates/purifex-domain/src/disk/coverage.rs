//! How much of what the volume says is used the scan explains. What it could not read is
//! said, never estimated.

use serde::{Deserialize, Serialize};

use super::bytes_text;

/// What a volume says of itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct VolumeUse {
    pub total: u64,
    pub free: u64,
}

impl VolumeUse {
    pub fn used(&self) -> u64 {
        self.total.saturating_sub(self.free)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Coverage {
    /// Only when a whole volume was scanned: a folder has nothing to be compared with.
    pub volume: Option<VolumeUse>,
    /// Bytes on disk, each file once.
    pub measured: u64,
    /// The folders whose contents could not be read.
    pub unreadable: Vec<String>,
    /// Links to other folders, which are not followed.
    pub links: u64,
    /// Entries whose content is only in the cloud, which are not downloaded.
    pub cloud_only: u64,
    /// Extra names of files already counted (hard links), and what they would have added.
    pub repeated_names: u64,
    pub repeated_bytes: u64,
    pub as_admin: bool,
    /// Why this scan could not be kept, if it could not. Not part of what is kept.
    #[serde(skip)]
    pub not_saved: Option<String>,
}

impl Coverage {
    /// Used according to the volume minus measured. Negative when more was measured than the
    /// volume says (it changed during the scan, say): it is shown as it is.
    pub fn unexplained(&self) -> Option<i64> {
        let used = self.volume?.used();
        Some(used as i64 - self.measured as i64)
    }

    fn folders_text(&self) -> String {
        match self.unreadable.len() {
            0 => "ninguna carpeta sin leer".into(),
            1 => "1 carpeta sin leer".into(),
            n => format!("{n} carpetas sin leer"),
        }
    }

    /// The line that must go with any figure of the scan.
    pub fn headline(&self) -> String {
        let folders = self.folders_text();
        match self.unexplained() {
            None => format!("Se analizó solo una carpeta · {folders}"),
            Some(n) if n >= 0 => format!("{} sin explicar · {folders}", bytes_text(n as u64)),
            Some(n) => format!(
                "Se midieron {} más de lo que el disco dice usar · {folders}",
                bytes_text(n.unsigned_abs())
            ),
        }
    }

    /// What explains how the figures were counted.
    pub fn notes(&self) -> Vec<String> {
        let mut notes = Vec::new();
        if self.repeated_names > 0 {
            notes.push(format!(
                "Los archivos con varios nombres (enlaces duros) se contaron una vez: {} que no se suman otra vez.",
                bytes_text(self.repeated_bytes)
            ));
        }
        if self.links > 0 {
            notes.push(format!(
                "{} enlaces a otras carpetas no se siguieron.",
                self.links
            ));
        }
        if self.cloud_only > 0 {
            notes.push(format!(
                "{} elementos están solo en la nube: no se descargaron ni se cuentan.",
                self.cloud_only
            ));
        }
        if !self.as_admin {
            notes.push("Se analizó sin permisos de administrador.".into());
        }
        if let Some(why) = &self.not_saved {
            notes.push(format!(
                "No se pudo guardar este análisis ({why}): tu IA verá uno anterior o ninguno."
            ));
        }
        notes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn coverage(used: u64, measured: u64) -> Coverage {
        Coverage {
            volume: Some(VolumeUse {
                total: used,
                free: 0,
            }),
            measured,
            ..Coverage::default()
        }
    }

    #[test]
    fn the_unexplained_part_is_used_minus_measured_and_can_be_negative() {
        assert_eq!(coverage(100, 60).unexplained(), Some(40));
        assert_eq!(coverage(60, 100).unexplained(), Some(-40));
        assert!(coverage(60 << 30, 100 << 30)
            .headline()
            .contains("más de lo que"));
        assert!(coverage(100 << 30, 60 << 30)
            .headline()
            .starts_with("40,0 GB sin explicar"));
    }

    #[test]
    fn a_folder_has_nothing_unexplained_and_says_it_was_only_a_folder() {
        let c = Coverage {
            unreadable: vec!["a".into(), "b".into()],
            ..Coverage::default()
        };
        assert_eq!(c.unexplained(), None);
        assert_eq!(
            c.headline(),
            "Se analizó solo una carpeta · 2 carpetas sin leer"
        );
    }

    #[test]
    fn the_notes_say_only_what_happened() {
        let mut c = Coverage {
            as_admin: true,
            ..Coverage::default()
        };
        assert!(c.notes().is_empty());
        (c.links, c.cloud_only, c.repeated_names) = (2, 3, 4);
        c.as_admin = false;
        assert_eq!(c.notes().len(), 4);
    }
}
