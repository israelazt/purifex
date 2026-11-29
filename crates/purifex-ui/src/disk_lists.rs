//! The lists of the Disk page: what takes most (partial while the scan goes) and the folders
//! opened one level at a time.

use purifex_domain::disk::{
    bytes_text, DiskBrowse, DiskNav, DiskReport, DiskTab, Folder, Part, ScanTree,
};
use purifex_domain::draw::Rect;
use purifex_domain::view::Action;

use crate::canvas::Canvas;
use crate::drivers_filters::{chip, Chip};
use crate::theme::{self, Tone};
use crate::widgets::{button, button_width, icon_box, panel, progress};

const ROW_H: f32 = 44.0;
const HEAD_H: f32 = 48.0;
const REST: &str = "Archivos sueltos y carpetas pequeñas";

/// One line of a list: a place of the disk and what can be done with it.
pub(crate) struct Row {
    label: String,
    bytes: u64,
    /// Not a folder of its own: what a folder has outside the ones listed.
    rest: bool,
    /// The button that goes inside it: its label and the names that lead there.
    enter: Option<(&'static str, Vec<String>)>,
    /// The names of the folder «Abrir carpeta» shows; none while the scan goes.
    open: Option<Vec<String>>,
}

/// The places found so far. Nothing can be done with them yet.
pub(crate) fn partial(parts: &[Part]) -> Vec<Row> {
    parts
        .iter()
        .map(|p| Row {
            label: p.label(),
            bytes: p.bytes,
            rest: p.rest,
            enter: None,
            open: None,
        })
        .collect()
}

fn largest(tree: &ScanTree, count: usize) -> Vec<Row> {
    tree.largest(count)
        .into_iter()
        .map(|part| {
            let names = tree.names_of(&part.path);
            let has_inside = names
                .as_ref()
                .and_then(|n| tree.folder_at(n))
                .is_some_and(|f| !f.children.is_empty());
            Row {
                label: part.label(),
                bytes: part.bytes,
                rest: part.rest,
                enter: names
                    .clone()
                    .filter(|_| has_inside)
                    .map(|n| ("Ver dentro", n)),
                open: names,
            }
        })
        .collect()
}

/// What a folder holds: its big subfolders and, apart, everything else.
fn inside(folder: &Folder, names: &[String]) -> Vec<Row> {
    let mut rows: Vec<Row> = folder
        .children
        .iter()
        .map(|child| {
            let mut to = names.to_vec();
            to.push(child.name.clone());
            Row {
                label: child.name.clone(),
                bytes: child.bytes,
                rest: false,
                enter: (!child.children.is_empty()).then(|| ("Entrar", to.clone())),
                open: Some(to),
            }
        })
        .collect();
    if folder.rest() > 0 {
        rows.push(Row {
            label: REST.into(),
            bytes: folder.rest(),
            rest: true,
            enter: None,
            open: Some(names.to_vec()),
        });
    }
    rows.sort_by_key(|row| std::cmp::Reverse(row.bytes));
    rows
}

/// The ways of looking and the one that is chosen. Returns its height.
pub(crate) fn result(c: &mut Canvas, report: &DiskReport, nav: &DiskNav, area: Rect) -> f32 {
    let tree = &report.tree;
    let mut y = area.y;
    y += tabs(c, report, nav, area);
    let next = Rect::new(area.x, y, area.w, 0.0);
    y += match nav.tab {
        DiskTab::Largest => table(
            c,
            "Lo que más ocupa · ningún byte aparece dos veces",
            &largest(tree, purifex_domain::disk::SHOWN_PARTS),
            tree.bytes(),
            next,
        ),
        DiskTab::Folders => folders(c, tree, nav, next),
        DiskTab::Categories => crate::disk_categories::draw(c, report, nav, next),
    };
    y - area.y
}

fn tabs(c: &mut Canvas, report: &DiskReport, nav: &DiskNav, area: Rect) -> f32 {
    let tree = &report.tree;
    let mut x = area.x;
    for (tab, label, count) in [
        (
            DiskTab::Largest,
            "Lo que más ocupa",
            largest(tree, purifex_domain::disk::SHOWN_PARTS).len(),
        ),
        (DiskTab::Folders, "Por carpetas", tree.root.children.len()),
        (
            DiskTab::Categories,
            "Por categoría",
            report.categories.len(),
        ),
    ] {
        let spec = Chip {
            label,
            count,
            active: nav.tab == tab,
            red: false,
            action: Action::BrowseDisk(DiskBrowse::Tab(tab)),
        };
        x += chip(c, x, area.y, &spec) + 10.0;
    }
    38.0 + 16.0
}

fn folders(c: &mut Canvas, tree: &ScanTree, nav: &DiskNav, area: Rect) -> f32 {
    // A path that is not in this tree (it should not happen) shows the root.
    let (names, folder) = match tree.folder_at(&nav.path) {
        Some(folder) => (nav.path.as_slice(), folder),
        None => (&[][..], &tree.root),
    };
    let mut y = area.y;
    y += way_back(c, tree, names, area);
    let title = format!(
        "{} · {}",
        tree.path_of(names).unwrap_or_default(),
        bytes_text(folder.bytes)
    );
    y += table(
        c,
        &title,
        &inside(folder, names),
        folder.bytes,
        Rect::new(area.x, y, area.w, 0.0),
    );
    y - area.y
}

/// A button for each folder above the one shown.
fn way_back(c: &mut Canvas, tree: &ScanTree, names: &[String], area: Rect) -> f32 {
    if names.is_empty() {
        return 0.0;
    }
    let (mut x, mut y) = (area.x, area.y);
    for depth in 0..names.len() {
        let label = match depth {
            0 => tree.root.name.as_str(),
            n => names[n - 1].as_str(),
        };
        let w = button_width(c, label);
        if x + w > area.right() && x > area.x {
            (x, y) = (area.x, y + 40.0);
        }
        let to = names[..depth].to_vec();
        button(
            c,
            Rect::new(x, y, w, 32.0),
            label,
            "folder-open",
            false,
            Some(Action::BrowseDisk(DiskBrowse::Into(to))),
        );
        x += w + 8.0;
    }
    y - area.y + 48.0
}

pub(crate) fn table(c: &mut Canvas, title: &str, rows: &[Row], total: u64, area: Rect) -> f32 {
    let height = HEAD_H + rows.len().max(1) as f32 * ROW_H;
    let rect = Rect::new(area.x, area.y, area.w, height);
    panel(c, rect);
    let head = Rect::new(rect.x, rect.y, rect.w, HEAD_H);
    c.text_cut(
        rect.x + 16.0,
        rect.y + 17.0,
        title,
        theme::eyebrow(theme::TEXT_3),
        rect.w - 32.0,
    );
    c.line(
        rect.x,
        head.bottom(),
        rect.right(),
        head.bottom(),
        theme::LINE,
    );
    if rows.is_empty() {
        c.text(
            rect.x + 16.0,
            rect.y + 62.0,
            "No hay archivos.",
            theme::mono(12.5, theme::TEXT_3),
        );
    }
    for (i, row) in rows.iter().enumerate() {
        let bar = Rect::new(rect.x, head.bottom() + i as f32 * ROW_H, rect.w, ROW_H);
        c.reveal(if i < 12 { 18 * i as u64 } else { 0 });
        line(c, row, total, bar);
    }
    c.reveal(0);
    height + 16.0
}

fn line(c: &mut Canvas, row: &Row, total: u64, bar: Rect) {
    let mid = bar.y + bar.h / 2.0;
    c.line(
        bar.x,
        bar.bottom() - 0.5,
        bar.right(),
        bar.bottom() - 0.5,
        theme::LINE_SOFT,
    );
    let (icon, tone) = if row.rest {
        ("layers", Tone::Gray)
    } else {
        ("folder-open", Tone::Blue)
    };
    icon_box(c, bar.x + 16.0, mid - 14.0, 28.0, icon, tone);
    let right = actions(c, row, bar);
    let size_x = right - 100.0;
    let bar_x = size_x - 140.0;
    c.text_cut(
        bar.x + 56.0,
        mid - 9.0,
        &row.label,
        theme::mono(12.0, theme::TEXT),
        bar_x - bar.x - 72.0,
    );
    let share = row.bytes as f32 * 100.0 / total.max(1) as f32;
    progress(c, Rect::new(bar_x, mid - 2.0, 120.0, 4.0), share);
    c.text(
        size_x,
        mid - 9.0,
        &bytes_text(row.bytes),
        theme::sans(13.0, theme::TEXT).bold(),
    );
}

/// The buttons of a row, from the right edge in. Returns where they begin.
fn actions(c: &mut Canvas, row: &Row, bar: Rect) -> f32 {
    let mid = bar.y + bar.h / 2.0;
    let mut right = bar.right() - 12.0;
    let mut put = |c: &mut Canvas, label: &str, icon, action| {
        let w = button_width(c, label);
        right -= w;
        let rect = Rect::new(right, mid - 15.0, w, 30.0);
        button(c, rect, label, icon, false, Some(action));
        right -= 8.0;
    };
    if let Some(names) = &row.open {
        put(
            c,
            "Abrir carpeta",
            "folder-open",
            Action::OpenDiskFolder(names.clone()),
        );
    }
    if let Some((label, names)) = &row.enter {
        let action = Action::BrowseDisk(DiskBrowse::Into(names.clone()));
        put(c, label, "layers", action);
    }
    right - 12.0
}
