//! What must not be taken without the person looking. When the folder an app registered is
//! still there (no uninstaller ran, or it failed or left the data), for some tools it is a
//! place of the person with much more than the program (its packages, its caches).

use crate::app_traces::{Evidence, Trace, TraceKind};

/// A folder this big is looked at before it goes.
pub const BIG_FOLDER: u64 = 500 * 1024 * 1024;

/// Where this computer keeps the profiles of its people, and the one they all share.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileFolders {
    pub root: String,
    pub public: String,
}

impl Default for ProfileFolders {
    /// Where Windows puts them unless someone moved them.
    fn default() -> Self {
        Self {
            root: r"C:\Users".into(),
            public: r"C:\Users\Public".into(),
        }
    }
}

/// Why this trace starts unchecked, if it does.
pub fn worth_a_look(trace: &Trace, profiles: &ProfileFolders) -> Option<&'static str> {
    if trace.kind != TraceKind::Folder || trace.evidence != Evidence::RegisteredInstall {
        return None;
    }
    if let Some(why) = in_a_profile(&trace.location, profiles) {
        Some(why)
    } else if trace.bytes > BIG_FOLDER {
        Some("pesa más de 500 MB")
    } else {
        None
    }
}

/// Inside the folder of a person (`C:\Users\name\...`) or one they share, but not where
/// programs are put (`AppData`).
fn in_a_profile(location: &str, profiles: &ProfileFolders) -> Option<&'static str> {
    const SHARED: &str = "está en una carpeta compartida de los perfiles";
    const OWN: &str = "está en tu carpeta personal";
    let location = comparable(location);
    if let Some(inside) = below(&location, &comparable(&profiles.public)) {
        return (!is_app_data(inside)).then_some(SHARED);
    }
    let inside = below(&location, &comparable(&profiles.root))?;
    let (name, rest) = inside.split_once('\\')?;
    let why = if name == "default" { SHARED } else { OWN };
    (!is_app_data(rest)).then_some(why)
}

/// A path as it is compared: without the long-path prefix, in lower case.
fn comparable(path: &str) -> String {
    let path = path.strip_prefix(r"\\?\").unwrap_or(path);
    path.trim_end_matches('\\').to_lowercase()
}

/// What `location` has below `folder`, if it is inside it.
fn below<'a>(location: &'a str, folder: &str) -> Option<&'a str> {
    let rest = location.strip_prefix(folder)?.strip_prefix('\\')?;
    (!folder.is_empty() && !rest.is_empty()).then_some(rest)
}

fn is_app_data(inside: &str) -> bool {
    inside.split('\\').next() == Some("appdata")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(location: &str, bytes: u64) -> Trace {
        Trace {
            location: location.into(),
            bytes,
            evidence: Evidence::RegisteredInstall,
            ..Default::default()
        }
    }

    fn usual() -> ProfileFolders {
        ProfileFolders::default()
    }

    #[test]
    fn long_paths_moved_profiles_and_shared_folders_are_told_as_they_are() {
        const OWN: &str = "está en tu carpeta personal";
        const SHARED: &str = "está en una carpeta compartida de los perfiles";
        let moved = ProfileFolders {
            root: r"D:\Perfiles".into(),
            public: r"D:\Perfiles\Public".into(),
        };
        for (location, profiles, why) in [
            (r"\\?\C:\Users\ana\.bun", usual(), OWN),
            (r"D:\Perfiles\ana\.bun", moved.clone(), OWN),
            (r"C:\Users\Public\Tool", usual(), SHARED),
            (r"C:\Users\Default\Tool", usual(), SHARED),
            (r"D:\Perfiles\Public\Tool", moved, SHARED),
        ] {
            let said = worth_a_look(&folder(location, 10), &profiles);
            assert_eq!(said, Some(why), "{location}");
        }
        for location in [r"C:\Users\Public", r"C:\Users\ana", r"C:\UsersOld\ana\x"] {
            assert_eq!(
                worth_a_look(&folder(location, 10), &usual()),
                None,
                "{location}"
            );
        }
    }

    #[test]
    fn the_folder_of_a_tool_in_the_profile_or_a_huge_one_is_looked_at_first() {
        let bun = folder(r"C:\Users\ana\.bun", 3_600_000_000);
        assert_eq!(
            worth_a_look(&bun, &usual()),
            Some("está en tu carpeta personal")
        );
        let game = folder(r"C:\Games\Big", BIG_FOLDER + 1);
        assert_eq!(worth_a_look(&game, &usual()), Some("pesa más de 500 MB"));
    }

    #[test]
    fn a_small_program_where_programs_are_put_and_other_traces_stay_checked() {
        for trace in [
            folder(r"C:\Users\ana\AppData\Local\Programs\Small", 10),
            folder(r"C:\Program Files\Small", 10),
            Trace {
                evidence: Evidence::NameMatch,
                ..folder(r"C:\Users\ana\.small", BIG_FOLDER * 2)
            },
        ] {
            assert_eq!(worth_a_look(&trace, &usual()), None, "{}", trace.location);
        }
    }
}
