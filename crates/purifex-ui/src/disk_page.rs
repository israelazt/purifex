//! The Disk page: what takes the room of the disk. Nothing is scanned until the person asks,
//! and every figure goes with what could not be measured.

use purifex_domain::disk::{bytes_text, DiskReport, DiskState, Part, SHOWN_PARTS};
use purifex_domain::draw::Rect;
use purifex_domain::view::{Action, Model};

use crate::apps_page::info;
use crate::canvas::Canvas;
use crate::page;
use crate::theme::{self, Tone};
use crate::widgets::{button, button_width, icon_box, panel, progress};

const ROW_H: f32 = 44.0;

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
    let next = Rect::new(area.x, y, area.w, 0.0);
    y += match &m.disk {
        DiskState::NotAsked => info(
            c,
            next,
            "Pulsa «Analizar disco». En un disco lleno puede tardar un minuto o más, y puedes seguir usando Purifex.",
        ),
        DiskState::Cancelled => info(c, next, "Cancelaste el análisis: no se muestra un resultado a medias."),
        DiskState::Failed(why) => page::error_box(c, next, why),
        DiskState::Scanning {
            files,
            bytes,
            seconds,
        } => {
            let text = format!(
                "Analizando… {files} archivos · {} leídos · {seconds} s",
                bytes_text(*bytes)
            );
            page::reading(c, Rect::new(area.x, y, area.w, 60.0), &text)
        }
        DiskState::Done(report) => done(c, report, next),
    };
    y - area.y
}

fn scan_button(c: &mut Canvas, state: &DiskState, area: Rect) {
    let (label, icon, action) = match state {
        DiskState::Scanning { .. } => ("Cancelar", "x", Action::CancelDiskScan),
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

fn done(c: &mut Canvas, report: &DiskReport, area: Rect) -> f32 {
    let mut y = area.y;
    y += summary(c, report, Rect::new(area.x, y, area.w, 0.0));
    y += table(
        c,
        &report.tree.largest(SHOWN_PARTS),
        report.tree.bytes(),
        Rect::new(area.x, y, area.w, 0.0),
    );
    y - area.y
}

/// The used and free room, what was measured and what the scan cannot explain.
fn summary(c: &mut Canvas, report: &DiskReport, area: Rect) -> f32 {
    let notes = report.coverage.notes();
    let height = 100.0 + notes.len() as f32 * 22.0;
    let rect = Rect::new(area.x, area.y, area.w, height);
    panel(c, rect);
    let x = rect.x + 18.0;
    let measured = format!(
        "{} medidos en {} archivos · {} s",
        bytes_text(report.tree.bytes()),
        report.tree.files(),
        report.seconds
    );
    let first = match &report.coverage.volume {
        Some(v) => format!(
            "{} · {} usados · {} libres",
            report.root,
            bytes_text(v.used()),
            bytes_text(v.free)
        ),
        None => report.root.clone(),
    };
    c.text(
        x,
        rect.y + 16.0,
        &first,
        theme::sans(17.0, theme::TEXT).bold(),
    );
    c.text(
        x,
        rect.y + 46.0,
        &measured,
        theme::mono(12.0, theme::TEXT_2),
    );
    c.text(
        x,
        rect.y + 70.0,
        &report.coverage.headline(),
        theme::mono(12.5, Tone::Amber.color()).bold(),
    );
    for (i, note) in notes.iter().enumerate() {
        c.text_cut(
            x,
            rect.y + 96.0 + i as f32 * 22.0,
            note,
            theme::mono(11.5, theme::TEXT_3),
            rect.w - 36.0,
        );
    }
    height + 16.0
}

fn table(c: &mut Canvas, parts: &[Part], total: u64, area: Rect) -> f32 {
    let height = 48.0 + parts.len().max(1) as f32 * ROW_H;
    let rect = Rect::new(area.x, area.y, area.w, height);
    panel(c, rect);
    let head = Rect::new(rect.x, rect.y, rect.w, 48.0);
    c.text_in(
        rect.x + 16.0,
        head,
        "Lo que más ocupa · ningún byte aparece dos veces",
        theme::eyebrow(theme::TEXT_3),
    );
    c.line(
        rect.x,
        head.bottom(),
        rect.right(),
        head.bottom(),
        theme::LINE,
    );
    if parts.is_empty() {
        c.text(
            rect.x + 16.0,
            rect.y + 62.0,
            "No hay archivos.",
            theme::mono(12.5, theme::TEXT_3),
        );
    }
    for (i, part) in parts.iter().enumerate() {
        let bar = Rect::new(rect.x, head.bottom() + i as f32 * ROW_H, rect.w, ROW_H);
        c.reveal(if i < 12 { 18 * i as u64 } else { 0 });
        row(c, part, total, bar);
    }
    c.reveal(0);
    height + 16.0
}

fn row(c: &mut Canvas, part: &Part, total: u64, bar: Rect) {
    let mid = bar.y + bar.h / 2.0;
    c.line(
        bar.x,
        bar.bottom() - 0.5,
        bar.right(),
        bar.bottom() - 0.5,
        theme::LINE_SOFT,
    );
    let (icon, tone) = if part.rest {
        ("layers", Tone::Gray)
    } else {
        ("folder-open", Tone::Blue)
    };
    icon_box(c, bar.x + 16.0, mid - 14.0, 28.0, icon, tone);
    let size_x = bar.right() - 110.0;
    let bar_x = size_x - 180.0;
    c.text_cut(
        bar.x + 56.0,
        mid - 9.0,
        &part.label(),
        theme::mono(12.0, theme::TEXT),
        bar_x - bar.x - 72.0,
    );
    let share = part.bytes as f32 * 100.0 / total.max(1) as f32;
    progress(c, Rect::new(bar_x, mid - 2.0, 160.0, 4.0), share);
    c.text(
        size_x,
        mid - 9.0,
        &bytes_text(part.bytes),
        theme::sans(13.0, theme::TEXT).bold(),
    );
}

#[cfg(test)]
mod tests {
    use purifex_domain::disk::{Coverage, RawFolder, ScanTree, VolumeUse};
    use purifex_domain::draw::Op;

    use super::*;
    use crate::canvas::testing::FakeText;

    fn render(disk: DiskState) -> (Vec<String>, Vec<Action>) {
        let mut c = Canvas::new(&FakeText, None);
        let m = Model {
            disk,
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

    #[test]
    fn nothing_is_scanned_until_asked_and_the_page_has_only_its_own_button() {
        let (texts, actions) = render(DiskState::NotAsked);
        assert_eq!(actions, [Action::ScanDisk]);
        assert!(has(&texts, "Analizar disco") || has(&texts, "ANALIZAR DISCO"));
    }

    #[test]
    fn while_scanning_it_tells_how_far_it_is_and_can_be_cancelled() {
        let (texts, actions) = render(DiskState::Scanning {
            files: 1200,
            bytes: 3 << 30,
            seconds: 9,
        });
        assert!(
            has(&texts, "1200 archivos · 3,0 GB leídos · 9 s"),
            "{texts:?}"
        );
        assert_eq!(actions, [Action::CancelDiskScan]);
    }

    #[test]
    fn the_result_shows_used_free_the_unexplained_part_and_the_largest_places() {
        let folder = |parent, name: &str, bytes| RawFolder {
            parent,
            name: name.into(),
            bytes,
            files: 1,
        };
        let tree = ScanTree::build(
            vec![folder(None, r"C:\", 0), folder(Some(0), "Games", 3 << 30)],
            0,
        );
        let coverage = Coverage {
            volume: Some(VolumeUse {
                total: 10 << 30,
                free: 5 << 30,
            }),
            measured: tree.bytes(),
            unreadable: vec!["x".into(), "y".into()],
            ..Coverage::default()
        };
        let report = DiskReport {
            root: r"C:\".into(),
            seconds: 61,
            tree,
            coverage,
        };
        let (texts, actions) = render(DiskState::Done(Box::new(report)));
        for wanted in [
            "5,0 GB usados · 5,0 GB libres",
            "2,0 GB sin explicar · 2 carpetas sin leer",
            r"C:\Games",
            "sin permisos de administrador",
        ] {
            assert!(has(&texts, wanted), "{wanted}: {texts:?}");
        }
        assert_eq!(actions, [Action::ScanDisk]);
    }
}
