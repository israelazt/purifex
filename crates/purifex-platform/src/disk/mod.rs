//! The disk: walking its folders and asking a volume how full it is. It only reads.

mod snapshots;
mod walker;
mod win;

#[cfg(test)]
mod tests;

use std::path::Path;

use purifex_domain::disk::{Places, VolumeUse, Volumes};

pub use snapshots::LocalDiskSnapshots;
pub use walker::WindowsDiskWalker;

pub struct WindowsVolumes;

/// Whether `root` is the root of a volume with a letter (`C:\`).
fn is_volume_root(root: &str) -> bool {
    let bytes = root.as_bytes();
    bytes.len() == 3 && bytes[0].is_ascii_alphabetic() && &bytes[1..] == br":\"
}

impl Volumes for WindowsVolumes {
    fn system_root(&self) -> String {
        let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
        format!(r"{drive}\")
    }

    fn places(&self) -> Places {
        let env = |name: &str| std::env::var(name).unwrap_or_default();
        Places {
            profile: env("USERPROFILE"),
            local_app_data: env("LOCALAPPDATA"),
            windows: env("WINDIR"),
            system_root: self.system_root(),
        }
    }

    fn use_of(&self, root: &str) -> Result<Option<VolumeUse>, String> {
        if !is_volume_root(root) {
            return Ok(None);
        }
        let (total, free) = win::volume_space(Path::new(root))
            .map_err(|e| format!("no se pudo leer el tamaño de {root}: {e}"))?;
        Ok(Some(VolumeUse { total, free }))
    }
}
