use purifex_domain::disk::{
    Category, CategoryKind, Class, Coverage, DiskNav, DiskTab, Part, RawFolder, ScanTree,
};
use purifex_domain::draw::Op;

use super::*;
use crate::canvas::testing::FakeText;

fn render(disk: DiskState, disk_nav: DiskNav) -> (Vec<String>, Vec<Action>) {
    let mut c = Canvas::new(&FakeText, None);
    let m = Model {
        disk,
        disk_nav,
        ..Model::default()
    };
    draw(&mut c, &m, Rect::new(0.0, 0.0, 1100.0, 0.0));
    let (list, hits) = c.finish();
    let texts = list.ops.iter().filter_map(|op| match op {
        Op::Text { text, .. } => Some(text.clone()),
        _ => None,
    });
    (
        texts.collect(),
        hits.into_iter().map(|h| h.action).collect(),
    )
}

fn has(texts: &[String], wanted: &str) -> bool {
    texts.iter().any(|t| t.contains(wanted))
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|n| (*n).to_string()).collect()
}

/// `C:\Games\One` (3 GB), with a loose 1 GB in `C:\Games`; 2 folders could not be read.
fn done_state() -> DiskState {
    let folder = |parent, name: &str, gb: u64| RawFolder {
        parent,
        name: name.into(),
        bytes: gb << 30,
        files: 1,
        marks: 0,
    };
    let tree = ScanTree::build(
        vec![
            folder(None, r"C:\", 0),
            folder(Some(0), "Games", 1),
            folder(Some(1), "One", 3),
        ],
        0,
    );
    let coverage = Coverage {
        volume: Some(VolumeUse {
            total: 12 << 30,
            free: 6 << 30,
        }),
        measured: tree.bytes(),
        unreadable: names(&[r"C:\secret", r"C:\other"]),
        ..Coverage::default()
    };
    DiskState::Done(Box::new(DiskReport {
        root: r"C:\".into(),
        seconds: 61,
        tree,
        coverage,
        categories: vec![Category {
            kind: CategoryKind::RustBuild,
            class: Class::Regenerable,
            bytes: 3 << 30,
            folders: 1,
            places: vec![Part {
                path: r"C:\Games\One".into(),
                bytes: 3 << 30,
                rest: false,
            }],
        }],
    }))
}

fn into(list: &[&str]) -> Action {
    Action::BrowseDisk(DiskBrowse::Into(names(list)))
}

#[test]
fn nothing_is_scanned_until_asked_and_the_page_has_only_its_own_button() {
    let (texts, actions) = render(DiskState::NotAsked, DiskNav::default());
    assert_eq!(actions, [Action::ScanDisk]);
    assert!(has(&texts, "ANALIZAR DISCO"));
}

#[test]
fn while_scanning_it_shows_where_it_is_and_the_biggest_so_far_as_partial() {
    let now = DiskProgress {
        files: 1200,
        bytes: 3 << 30,
        seconds: 9,
        current: r"C:\Users\yo\deep".into(),
        largest: vec![Part {
            path: r"C:\Users\yo".into(),
            bytes: 2 << 30,
            rest: false,
        }],
    };
    let (texts, actions) = render(DiskState::Scanning(now), DiskNav::default());
    for wanted in [
        "1200 archivos · 3,0 GB leídos · 9 s",
        r"C:\Users\yo\deep",
        "Parcial",
        "2,0 GB",
    ] {
        assert!(has(&texts, wanted), "{wanted}: {texts:?}");
    }
    assert!(!has(&texts, "%"), "no made-up percentage");
    assert_eq!(actions, [Action::CancelDiskScan], "nothing to open yet");
}

#[test]
fn the_result_shows_used_free_the_unexplained_part_and_the_largest_places() {
    let (texts, actions) = render(done_state(), DiskNav::default());
    for wanted in [
        "6,0 GB usados · 6,0 GB libres",
        "2,0 GB sin explicar · 2 carpetas sin leer",
        r"C:\Games\One",
        "sin permisos de administrador",
    ] {
        assert!(has(&texts, wanted), "{wanted}: {texts:?}");
    }
    assert!(!has(&texts, r"C:\secret"), "the list is shown on request");
    assert!(actions.contains(&Action::BrowseDisk(DiskBrowse::ToggleUnreadable)));
    assert!(actions.contains(&Action::OpenDiskFolder(names(&["Games", "One"]))));
}

#[test]
fn the_unreadable_folders_are_listed_when_asked() {
    let nav = DiskNav {
        unreadable_open: true,
        ..DiskNav::default()
    };
    let (texts, _) = render(done_state(), nav);
    assert!(has(&texts, r"C:\secret") && has(&texts, r"C:\other"));
}

#[test]
fn the_folders_open_one_level_at_a_time_with_a_way_back() {
    let at = |path: &[&str]| DiskNav {
        tab: DiskTab::Folders,
        path: names(path),
        ..DiskNav::default()
    };
    let (_, root) = render(done_state(), at(&[]));
    assert!(root.contains(&into(&["Games"])));
    assert!(!root.contains(&into(&["Games", "One"])), "one level");

    let (texts, games) = render(done_state(), at(&["Games"]));
    assert!(has(&texts, r"C:\Games · 4,0 GB"), "{texts:?}");
    assert!(has(&texts, "Archivos sueltos y carpetas pequeñas"));
    assert!(games.contains(&into(&[])), "the way back to the root");
    assert!(games.contains(&Action::OpenDiskFolder(names(&["Games", "One"]))));
    assert!(games.contains(&Action::OpenDiskFolder(names(&["Games"]))));
    assert!(
        !games.contains(&into(&["Games", "One"])),
        "a folder with nothing inside is not entered"
    );
}

#[test]
fn each_category_says_whose_it_is_and_opens_with_what_removing_it_costs() {
    let nav = |category| DiskNav {
        tab: DiskTab::Categories,
        category,
        ..DiskNav::default()
    };
    let open = Action::BrowseDisk(DiskBrowse::Category(CategoryKind::RustBuild));
    let (texts, actions) = render(done_state(), nav(None));
    for wanted in ["Compilaciones de Rust", "Se puede regenerar", "3,0 GB"] {
        assert!(has(&texts, wanted), "{wanted}: {texts:?}");
    }
    assert!(actions.contains(&open));
    assert!(!has(&texts, "empieza de cero"));

    let (texts, actions) = render(done_state(), nav(Some(CategoryKind::RustBuild)));
    assert!(has(&texts, "empieza de cero"), "{texts:?}");
    assert!(has(&texts, "todavía no borra"));
    assert!(actions.contains(&Action::OpenDiskFolder(names(&["Games", "One"]))));
}
