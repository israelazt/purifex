//! What a forced removal must not take without the person looking. No uninstaller ran, so
//! the whole folder the app registered is still there, and for some tools that folder is a
//! place of the person with much more than the program (its packages, its caches).

use crate::app_traces::{Evidence, Trace, TraceKind};

/// A folder this big is looked at before it goes.
pub const BIG_FOLDER: u64 = 500 * 1024 * 1024;

/// Why this trace of a forced removal starts unchecked, if it does.
pub fn worth_a_look(trace: &Trace) -> Option<&'static str> {
    if trace.kind != TraceKind::Folder || trace.evidence != Evidence::RegisteredInstall {
        return None;
    }
    if in_a_profile(&trace.location) {
        Some("está en tu carpeta personal")
    } else if trace.bytes > BIG_FOLDER {
        Some("pesa más de 500 MB")
    } else {
        None
    }
}

/// Inside the folder of a person (`C:\Users\name\...`), but not where programs are put
/// (`AppData`).
fn in_a_profile(location: &str) -> bool {
    let lower = location.to_lowercase();
    let mut parts = lower.split('\\').skip(1);
    parts.next() == Some("users")
        && parts.next().is_some()
        && parts.next().is_some_and(|folder| folder != "appdata")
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

    #[test]
    fn the_folder_of_a_tool_in_the_profile_or_a_huge_one_is_looked_at_first() {
        let bun = folder(r"C:\Users\ana\.bun", 3_600_000_000);
        assert_eq!(worth_a_look(&bun), Some("está en tu carpeta personal"));
        let game = folder(r"C:\Games\Big", BIG_FOLDER + 1);
        assert_eq!(worth_a_look(&game), Some("pesa más de 500 MB"));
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
            assert_eq!(worth_a_look(&trace), None, "{}", trace.location);
        }
    }
}
