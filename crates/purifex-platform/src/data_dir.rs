//! Where Purifex keeps its data: `%LOCALAPPDATA%\Fexarium\Purifex`, the folder its
//! install contract (`fexarium.json`) declares. A PC that already has data in
//! `%LOCALAPPDATA%\Purifex`, where it was before, keeps using it: the quarantine and
//! its log hold whole paths, so moving them would break putting things back.

use std::path::{Path, PathBuf};

/// The data folder under `local`, which is the user's `LOCALAPPDATA`.
fn under(local: &Path) -> PathBuf {
    let current = local.join("Fexarium").join("Purifex");
    let earlier = local.join("Purifex");
    if !current.is_dir() && earlier.is_dir() {
        earlier
    } else {
        current
    }
}

/// The data folder of this user, if Windows says where `LOCALAPPDATA` is.
pub(crate) fn data_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|local| under(Path::new(&local)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_data_goes_to_the_fexarium_folder_unless_only_the_earlier_one_is_there() {
        let local = std::env::temp_dir().join(format!("purifex-data-{}", std::process::id()));
        let current = local.join("Fexarium").join("Purifex");
        let earlier = local.join("Purifex");
        assert_eq!(under(&local), current);
        std::fs::create_dir_all(&earlier).expect("the earlier folder");
        assert_eq!(under(&local), earlier);
        std::fs::create_dir_all(&current).expect("the current folder");
        assert_eq!(under(&local), current);
        std::fs::remove_dir_all(&local).expect("clean up");
    }
}
