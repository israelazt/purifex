//! The folders by what they are: each category with whose it is and, opened, what it is,
//! what removing it would mean and where it is. Nothing here removes anything.

use purifex_domain::disk::{
    bytes_text, Category, Class, DiskBrowse, DiskNav, DiskReport, Part, ScanTree,
};
use purifex_domain::draw::Rect;
use purifex_domain::view::Action;

use crate::canvas::Canvas;
use crate::theme::{self, Tone};
use crate::widgets::{button, button_width, panel, tag};

const ROW_H: f32 = 52.0;
const PLACE_H: f32 = 40.0;

pub(crate) fn draw(c: &mut Canvas, report: &DiskReport, nav: &DiskNav, area: Rect) -> f32 {
    let mut y = area.y;
    c.text(
        area.x + 2.0,
        y,
        "Solo aparece lo que se reconoce con prueba. Purifex todavía no borra nada de aquí.",
        theme::mono(11.5, theme::TEXT_3),
    );
    y += 28.0;
    for category in &report.categories {
        let open = nav.category == Some(category.kind);
        y += row(c, category, open, Rect::new(area.x, y, area.w, ROW_H));
        if open {
            y += detail(c, &report.tree, category, Rect::new(area.x, y, area.w, 0.0));
        }
        y += 8.0;
    }
    y - area.y
}

fn tone(class: Class) -> Tone {
    match class {
        Class::Regenerable => Tone::Green,
        Class::Yours => Tone::Blue,
        Class::Windows => Tone::Amber,
        Class::Unknown => Tone::Gray,
    }
}

fn row(c: &mut Canvas, category: &Category, open: bool, rect: Rect) -> f32 {
    panel(c, rect);
    let mid = rect.y + rect.h / 2.0;
    c.text_in(
        rect.x + 18.0,
        rect,
        category.kind.label(),
        theme::sans(14.0, theme::TEXT).bold(),
    );
    let label = if open { "Ocultar" } else { "Ver" };
    let w = button_width(c, "Ocultar");
    let go = Rect::new(rect.right() - 12.0 - w, mid - 15.0, w, 30.0);
    let action = Action::BrowseDisk(DiskBrowse::Category(category.kind));
    button(c, go, label, "layers", false, Some(action));
    c.text(
        go.x - 110.0,
        mid - 9.0,
        &bytes_text(category.bytes),
        theme::sans(13.5, theme::TEXT).bold(),
    );
    tag(
        c,
        go.x - 320.0,
        mid - 11.0,
        category.class.label(),
        tone(category.class),
        None,
    );
    rect.h
}

fn detail(c: &mut Canvas, tree: &ScanTree, category: &Category, area: Rect) -> f32 {
    let style = theme::mono(12.0, theme::TEXT_2);
    let mut y = area.y + 10.0;
    for text in [
        category.kind.what().to_string(),
        format!("Si lo quitas: {}", category.kind.cost()),
    ] {
        y += c.paragraph(area.x + 18.0, y, area.w - 36.0, &text, style, None) + 8.0;
    }
    for place in &category.places {
        y += place_row(c, tree, place, Rect::new(area.x, y, area.w, PLACE_H));
    }
    y - area.y + 4.0
}

fn place_row(c: &mut Canvas, tree: &ScanTree, place: &Part, bar: Rect) -> f32 {
    c.line(bar.x, bar.y, bar.right(), bar.y, theme::LINE_SOFT);
    // A folder too small to be in the tree is listed, but cannot be opened from here.
    if let Some(names) = tree.names_of(&place.path) {
        let w = button_width(c, "Abrir carpeta");
        let rect = Rect::new(bar.right() - 12.0 - w, bar.y + 5.0, w, 30.0);
        let action = Action::OpenDiskFolder(names);
        button(c, rect, "Abrir carpeta", "folder-open", false, Some(action));
    }
    let size_x = bar.right() - 290.0;
    c.text(
        size_x,
        bar.y + 11.0,
        &bytes_text(place.bytes),
        theme::sans(13.0, theme::TEXT).bold(),
    );
    c.text_cut(
        bar.x + 18.0,
        bar.y + 12.0,
        &place.path,
        theme::mono(11.5, theme::TEXT),
        size_x - bar.x - 36.0,
    );
    bar.h
}
