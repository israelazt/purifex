//! The Disk page: what takes the room of the disk. Nothing is scanned until the person asks,
//! and every figure goes with what could not be measured.

use purifex_domain::disk::{
    bytes_text, DiskBrowse, DiskProgress, DiskReport, DiskState, VolumeUse,
};
use purifex_domain::draw::Rect;
use purifex_domain::view::{Action, Model};

use crate::apps_page::info;
use crate::canvas::Canvas;
use crate::disk_lists;
use crate::page;
use crate::theme::{self, Tone};
use crate::widgets::{button, button_width, panel, progress};

/// The most unreadable folders drawn; the JSON of the command line has them all.
const SHOWN_UNREADABLE: usize = 200;

pub fn draw(c: &mut Canvas, m: &Model, area: Rect) -> f32 {
    let mut y = area.y;
    y += page::titles(
        c,
        area,
        "Disco",
        "qué ocupa tu disco",
        "Disco",
        "Recorre el disco del sistema y muestra qué ocupa más, en bytes reales en disco. Solo lee: no borra ni cambia nada.",
    );
    scan_button(c, &m.disk, area);
    if let Some(error) = &m.error {
        y += page::error_box(c, Rect::new(area.x, y, area.w, 0.0), error);
    }
    let next = Rect::new(area.x, y, area.w, 0.0);
    y += match &m.disk {
        DiskState::NotAsked => info(
            c,
            next,
            "Pulsa «Analizar disco». En un disco lleno puede tardar un minuto o más, y puedes seguir usando Purifex.",
        ),
        DiskState::Cancelled => info(c, next, "Cancelaste el análisis: no se muestra un resultado a medias."),
        DiskState::Failed(why) => page::error_box(c, next, why),
        DiskState::Scanning(now) => scanning(c, now, next),
        DiskState::Done(report) => done(c, m, report, next),
    };
    y - area.y
}

fn scan_button(c: &mut Canvas, state: &DiskState, area: Rect) {
    let (label, icon, action) = match state {
        DiskState::Scanning(_) => ("Cancelar", "x", Action::CancelDiskScan),
        DiskState::Done(_) => ("Analizar de nuevo", "hard-drive", Action::ScanDisk),
        _ => ("Analizar disco", "hard-drive", Action::ScanDisk),
    };
    let w = button_width(c, label);
    button(
        c,
        Rect::new(area.right() - w, area.y, w, 44.0),
        label,
        icon,
        !state.is_scanning(),
        Some(action),
    );
}

/// How far the scan is. No percentage: how many files there are is not known.
fn scanning(c: &mut Canvas, now: &DiskProgress, area: Rect) -> f32 {
    let rect = Rect::new(area.x, area.y, area.w, 76.0);
    panel(c, rect);
    let counted = format!(
        "Analizando… {} archivos · {} leídos · {} s",
        now.files,
        bytes_text(now.bytes),
        now.seconds
    );
    c.text(
        rect.x + 18.0,
        rect.y + 16.0,
        &counted,
        theme::sans(15.0, theme::TEXT).bold(),
    );
    c.text_cut(
        rect.x + 18.0,
        rect.y + 46.0,
        &now.current,
        theme::mono(11.5, theme::TEXT_3),
        rect.w - 36.0,
    );
    let mut used = rect.h + 16.0;
    if !now.largest.is_empty() {
        used += disk_lists::table(
            c,
            "Parcial · lo más grande leído hasta ahora, todavía puede cambiar",
            &disk_lists::partial(&now.largest),
            now.bytes,
            Rect::new(area.x, area.y + used, area.w, 0.0),
        );
    }
    used
}

fn done(c: &mut Canvas, m: &Model, report: &DiskReport, area: Rect) -> f32 {
    let mut y = area.y;
    y += summary(c, report, m.disk_nav.unreadable_open, area);
    if m.disk_nav.unreadable_open {
        y += unreadable(
            c,
            &report.coverage.unreadable,
            Rect::new(area.x, y, area.w, 0.0),
        );
    }
    y += disk_lists::result(
        c,
        &report.tree,
        &m.disk_nav,
        Rect::new(area.x, y, area.w, 0.0),
    );
    y - area.y
}

/// The bar of used and free room. Returns its height.
fn volume_bar(c: &mut Canvas, v: &VolumeUse, area: Rect) -> f32 {
    let percent = v.used() as f32 * 100.0 / v.total.max(1) as f32;
    progress(c, Rect::new(area.x, area.y, area.w, 10.0), percent);
    22.0
}

/// The coverage box: used and free, what was measured and what the scan cannot explain.
fn summary(c: &mut Canvas, report: &DiskReport, open: bool, area: Rect) -> f32 {
    let coverage = &report.coverage;
    let bar_h = if coverage.volume.is_some() { 22.0 } else { 0.0 };
    let notes = coverage.notes();
    let height = 100.0 + bar_h + notes.len() as f32 * 22.0;
    let rect = Rect::new(area.x, area.y, area.w, height);
    panel(c, rect);
    volume(c, report, rect);
    let below = Rect::new(rect.x, rect.y + bar_h, rect.w, rect.h - bar_h);
    figures(c, report, &notes, below);
    if !coverage.unreadable.is_empty() {
        unreadable_button(c, open, below);
    }
    height + 16.0
}

/// The title of the box and, for a whole volume, the bar of used and free room.
fn volume(c: &mut Canvas, report: &DiskReport, rect: Rect) {
    let x = rect.x + 18.0;
    let title = theme::sans(17.0, theme::TEXT).bold();
    let Some(v) = &report.coverage.volume else {
        c.text(x, rect.y + 16.0, &report.root, title);
        return;
    };
    let text = format!(
        "{} · {} usados · {} libres",
        report.root,
        bytes_text(v.used()),
        bytes_text(v.free)
    );
    c.text(x, rect.y + 16.0, &text, title);
    volume_bar(c, v, Rect::new(x, rect.y + 46.0, rect.w - 36.0, 0.0));
}

fn figures(c: &mut Canvas, report: &DiskReport, notes: &[String], area: Rect) {
    let x = area.x + 18.0;
    let measured = format!(
        "{} medidos en {} archivos · {} s",
        bytes_text(report.tree.bytes()),
        report.tree.files(),
        report.seconds
    );
    c.text(
        x,
        area.y + 46.0,
        &measured,
        theme::mono(12.0, theme::TEXT_2),
    );
    c.text(
        x,
        area.y + 70.0,
        &report.coverage.headline(),
        theme::mono(12.5, Tone::Amber.color()).bold(),
    );
    for (i, note) in notes.iter().enumerate() {
        c.text_cut(
            x,
            area.y + 96.0 + i as f32 * 22.0,
            note,
            theme::mono(11.5, theme::TEXT_3),
            area.w - 36.0,
        );
    }
}

fn unreadable_button(c: &mut Canvas, open: bool, area: Rect) {
    let label = if open {
        "Ocultar carpetas sin leer"
    } else {
        "Ver carpetas sin leer"
    };
    let w = button_width(c, label);
    button(
        c,
        Rect::new(area.right() - 16.0 - w, area.y + 60.0, w, 32.0),
        label,
        "circle-alert",
        false,
        Some(Action::BrowseDisk(DiskBrowse::ToggleUnreadable)),
    );
}

fn unreadable(c: &mut Canvas, folders: &[String], area: Rect) -> f32 {
    const LINE_H: f32 = 20.0;
    let shown = folders.len().min(SHOWN_UNREADABLE);
    let more = folders.len() - shown;
    let height = 28.0 + (shown + usize::from(more > 0)) as f32 * LINE_H;
    let rect = Rect::new(area.x, area.y, area.w, height);
    panel(c, rect);
    let style = theme::mono(11.5, theme::TEXT_2);
    for (i, folder) in folders.iter().take(shown).enumerate() {
        c.text_cut(
            rect.x + 18.0,
            rect.y + 14.0 + i as f32 * LINE_H,
            folder,
            style,
            rect.w - 36.0,
        );
    }
    if more > 0 {
        let text = format!("…y {more} más. Todas están en «purifex disk scan --json».");
        c.text(
            rect.x + 18.0,
            rect.y + 14.0 + shown as f32 * LINE_H,
            &text,
            theme::mono(11.5, theme::TEXT_3),
        );
    }
    height + 16.0
}

#[cfg(test)]
mod tests;
