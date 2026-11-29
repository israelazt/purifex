use super::*;

/// A walk made of `(parent, name, bytes, marks)` below a root.
fn walk(root: &str, below: &[(usize, &str, u64, u8)]) -> Vec<RawFolder> {
    let mut folders = vec![RawFolder {
        name: root.into(),
        ..RawFolder::default()
    }];
    folders.extend(below.iter().map(|&(parent, name, bytes, marks)| RawFolder {
        parent: Some(parent),
        name: name.into(),
        bytes,
        files: 1,
        marks,
    }));
    folders
}

fn places() -> Places {
    Places {
        profile: r"C:\Users\ana".into(),
        local_app_data: r"C:\Users\ana\AppData\Local".into(),
        windows: r"C:\Windows".into(),
        system_root: r"C:\".into(),
    }
}

fn kinds(folders: &[RawFolder]) -> Vec<(CategoryKind, u64)> {
    categorize(folders, &places())
        .into_iter()
        .map(|c| (c.kind, c.bytes))
        .collect()
}

#[test]
fn a_target_folder_is_a_rust_build_only_with_both_proofs() {
    for (beside, inside, is) in [
        (CARGO_TOML, CACHEDIR_TAG, true),
        (CARGO_TOML, 0, false),
        (0, CACHEDIR_TAG, false),
        (PACKAGE_JSON, CACHEDIR_TAG, false),
    ] {
        let folders = walk(r"C:\", &[(0, "p", 0, beside), (1, "target", 9, inside)]);
        assert_eq!(!kinds(&folders).is_empty(), is, "{beside} {inside}");
    }
    let other = walk(
        r"C:\",
        &[(0, "p", 0, CARGO_TOML), (1, "targets", 9, CACHEDIR_TAG)],
    );
    assert!(kinds(&other).is_empty(), "a similar name is not it");
}

#[test]
fn node_modules_needs_its_package_and_what_is_nested_counts_once() {
    let alone = walk(r"C:\", &[(0, "p", 0, 0), (1, "node_modules", 9, 0)]);
    assert!(kinds(&alone).is_empty());
    let nested = walk(
        r"C:\",
        &[
            (0, "p", 0, PACKAGE_JSON),
            (1, "node_modules", 10, 0),
            (2, "dep", 5, PACKAGE_JSON),
            (3, "node_modules", 3, 0),
            (0, "q", 0, PACKAGE_JSON),
            (5, "Node_Modules", 2, 0),
        ],
    );
    let found = categorize(&nested, &places());
    assert_eq!((found[0].bytes, found[0].folders), (20, 2));
    assert_eq!(found[0].places[0].path, r"C:\p\node_modules");
    assert_eq!(found[0].places[0].bytes, 18);
}

/// The chain of folders of `path` below `C:\`, with `bytes` in the last one.
fn chain(path: &str, bytes: u64) -> Vec<RawFolder> {
    let names: Vec<&str> = path.split('\\').collect();
    let below: Vec<(usize, &str, u64, u8)> = names
        .iter()
        .enumerate()
        .map(|(i, n)| (i, *n, if i + 1 == names.len() { bytes } else { 0 }, 0))
        .collect();
    walk(r"C:\", &below)
}

#[test]
fn a_known_place_is_matched_by_its_whole_path_and_not_by_its_name() {
    use CategoryKind as K;
    for (path, expected) in [
        (r"Users\ana\AppData\Local\npm-cache", Some(K::NpmCache)),
        (r"users\ANA\appdata\local\uv\cache", Some(K::UvCache)),
        (r"Users\ana\AppData\Local\uv\python", None),
        (r"Users\ana\AppData\Local\pnpm\global", None),
        (r"Users\other\AppData\Local\npm-cache", None),
        (r"backup\npm-cache", None),
        (r"Users\ana\Downloads", Some(K::Downloads)),
        (r"Users\ana\Documents\Downloads", None),
        (r"Windows\WinSxS", Some(K::WindowsComponents)),
        ("Riot Games", Some(K::Games)),
    ] {
        let found = kinds(&chain(path, 7));
        assert_eq!(found.first().map(|f| f.0), expected, "{path}");
    }
}

#[test]
fn a_walk_of_a_folder_still_finds_the_places_below_it() {
    let folders = walk(r"C:\Users\ana", &[(0, "Downloads", 4, 0)]);
    assert_eq!(kinds(&folders), [(CategoryKind::Downloads, 4)]);
}

#[test]
fn the_data_of_purifex_is_broken_down_and_only_shown() {
    let mut folders = chain(r"Users\ana\AppData\Local\Purifex", 1);
    let purifex = folders.len() - 1;
    for (name, bytes) in [("quarantine", 2), ("edge-profile", 50)] {
        folders.push(RawFolder {
            parent: Some(purifex),
            name: name.into(),
            bytes,
            files: 1,
            marks: 0,
        });
    }
    let found = categorize(&folders, &places());
    assert_eq!((found[0].class, found[0].bytes), (Class::Unknown, 53));
    assert!(found[0].places[0].path.ends_with(r"Purifex\edge-profile"));
    assert_eq!(found[0].places.len(), 2);
}

#[test]
fn only_what_a_person_alone_can_judge_is_called_theirs() {
    use CategoryKind as K;
    for kind in K::ALL {
        let yours = matches!(
            kind,
            K::VirtualMachines | K::AndroidEmulators | K::Games | K::Downloads
        );
        assert_eq!(kind.class() == Class::Yours, yours, "{kind:?}");
        assert!(!kind.label().is_empty() && !kind.cost().is_empty());
    }
    assert!(K::NodeModules.cost().contains("enlaces duros"));
}

#[test]
fn a_mark_is_the_whole_name_of_a_proof_file() {
    assert_eq!(mark_of("cargo.TOML"), CARGO_TOML);
    assert_eq!(mark_of("Cargo.toml.bak"), 0);
}
