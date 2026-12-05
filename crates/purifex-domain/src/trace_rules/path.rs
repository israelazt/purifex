//! The rule of a folder in the `PATH`.

use crate::app_traces::{Candidate, Evidence};
use crate::reference::path_refers_to;
use crate::seeds::Seeds;

/// What proves a folder of the `PATH` is the app's, and the sentence that says it.
pub(super) fn judge(
    seeds: &Seeds,
    key: &str,
    candidate: &Candidate,
) -> Option<(Evidence, Option<String>)> {
    let proof = evidence(seeds, key, candidate)?;
    let written = candidate.value.as_deref().unwrap_or_default();
    Some((
        proof,
        Some(format!("carpeta de la app en el PATH: {written}")),
    ))
}

/// A folder of the `PATH` that, written out, is the app's folder or is inside it.
fn evidence(seeds: &Seeds, key: &str, candidate: &Candidate) -> Option<Evidence> {
    let folder = seeds.folder.as_deref()?;
    let written_out = candidate.text.as_deref()?;
    candidate.value.as_deref().filter(|v| !v.is_empty())?;
    (crate::path_list::is_environment(key) && path_refers_to(written_out, folder))
        .then_some(Evidence::PathReference)
}

#[cfg(test)]
mod tests {
    use crate::app_traces::propose_with;
    use crate::app_traces::{Candidate, TraceKind};
    use crate::apps::InstalledApp;
    use crate::path_list::{OF_THE_MACHINE, OF_THE_USER};

    fn entry(key: &str, written: &str, written_out: &str) -> Candidate {
        Candidate {
            kind: TraceKind::PathEntry,
            location: key.into(),
            value: Some(written.into()),
            text: Some(written_out.into()),
            ..Default::default()
        }
    }

    #[test]
    fn a_folder_of_the_path_inside_the_apps_folder_is_its_trace_and_no_other() {
        let app = InstalledApp {
            id: "HKCU:Bun".into(),
            name: "Bun".into(),
            install_location: Some(r"C:\Users\ana\.bun".into()),
            ..Default::default()
        };
        let inside = r"C:\Users\ana\.bun\bin";
        let longer = r"C:\Users\ana\.bundle";
        let found = [
            entry(OF_THE_USER, r"%USERPROFILE%\.bun\bin", inside),
            entry(OF_THE_MACHINE, longer, longer),
            entry(r"HKCU\Software\X", inside, inside),
        ];
        let seeds = crate::seeds::seeds_of(&app);
        let proposed = propose_with(&app, &[], &seeds, &found);
        assert_eq!(proposed.len(), 1, "{proposed:?}");
        assert_eq!(
            proposed[0].value.as_deref(),
            Some(r"%USERPROFILE%\.bun\bin")
        );
        assert!(proposed[0].why.contains("PATH"));
    }
}
