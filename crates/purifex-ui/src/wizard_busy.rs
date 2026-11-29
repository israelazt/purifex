//! What a window of a way shows while something is going on: the sign of it, under the heading.

use purifex_domain::apps::size_text;
use purifex_domain::draw::Rect;

use crate::canvas::Canvas;
use crate::dialog_view::{Busy, Check};
use crate::{loaders, theme};

const WAITING_LINE: &str = "Esperando al desinstalador";
/// The room the waiting line takes under the body.
const WAITING_H: f32 = 32.0;
/// The radius of the spinner: it stays inside the icon box of the heading (40 wide).
const SPINNER_R: f32 = 13.0;
/// The name of the animation of each tick: no list has more parts than the search.
const TICKS: [&str; 4] = ["tick-0", "tick-1", "tick-2", "tick-3"];
const TICK_MS: u64 = 220;
/// The room the bar and its words take.
const PROGRESS_H: f32 = 52.0;
/// The height of one part of a checklist.
const CHECK_H: f32 = 36.0;

/// The room `busy` adds to the height of a window.
pub(crate) fn height(busy: &Busy) -> f32 {
    match busy {
        Busy::None => 0.0,
        Busy::Spinner => WAITING_H,
        Busy::Checklist(parts) => parts.len() as f32 * CHECK_H + 16.0,
        Busy::Progress { .. } => PROGRESS_H,
    }
}

/// Draws `busy` in a window whose heading starts at `rect` and whose body ends at `y`.
pub(crate) fn draw(c: &mut Canvas, busy: &Busy, rect: Rect, y: f32) {
    match busy {
        Busy::None => {}
        Busy::Spinner => waiting(c, rect, y),
        Busy::Checklist(parts) => checklist(c, parts, rect, y),
        Busy::Progress {
            done,
            total,
            bytes_done,
        } => progress(c, rect, y, (*done, *total), *bytes_done),
    }
}

/// A spinner inside the icon box of the heading (which has no icon meanwhile) and a line that
/// says what is waited for.
fn waiting(c: &mut Canvas, rect: Rect, y: f32) {
    loaders::spinner(c, rect.x + 44.0, rect.y + 44.0, SPINNER_R, theme::AMBER);
    let style = theme::mono(12.5, theme::TEXT_3);
    let x = rect.x + 28.0;
    let after = x + c.width(WAITING_LINE, &style);
    c.text(x, y + 14.0, WAITING_LINE, style);
    loaders::breathing_dots(c, after, y + 14.0, style);
}

/// A bar of how many are done, and in words how many and how much room they took.
fn progress(c: &mut Canvas, rect: Rect, y: f32, (done, total): (usize, usize), bytes: u64) {
    let bar = Rect::new(rect.x + 28.0, y + 18.0, rect.w - 56.0, 6.0);
    let fraction = done as f32 / total.max(1) as f32;
    loaders::progress_bar(c, bar, fraction, theme::ACCENT);
    let said = format!(
        "{done} de {total} · {}",
        size_text(Some(bytes.div_ceil(1024)))
    );
    c.text(
        bar.x,
        bar.bottom() + 12.0,
        &said,
        theme::mono(12.5, theme::TEXT_3),
    );
}

/// One row per part: ticked when done, spinning the first that is not, dim the ones to come.
fn checklist(c: &mut Canvas, parts: &[Check], rect: Rect, y: f32) {
    let current = parts.iter().position(|p| !p.done);
    for (i, part) in parts.iter().enumerate() {
        let row = Rect::new(
            rect.x + 28.0,
            y + 16.0 + CHECK_H * i as f32,
            rect.w - 56.0,
            CHECK_H,
        );
        let (middle, going) = (row.y + CHECK_H / 2.0, current == Some(i));
        let color = if part.done || going {
            theme::TEXT
        } else {
            theme::TEXT_3
        };
        c.icon(part.icon, row.x, middle - 9.0, 18.0, color);
        c.text_in(row.x + 30.0, row, part.label, theme::mono(12.5, color));
        let at = row.right() - 12.0;
        // The tick of a part that has just finished grows into place.
        let grown = TICKS.get(i).map_or(1.0, |key| {
            c.follow(key, if part.done { 1.0 } else { 0.0 }, TICK_MS)
        });
        if part.done {
            let size = 18.0 * (0.6 + 0.4 * grown);
            let (x, y) = (at - size / 2.0, middle - size / 2.0);
            c.icon("circle-check", x, y, size, theme::ACCENT);
        } else if going {
            loaders::spinner(c, at, middle, 8.0, theme::AMBER);
        } else {
            c.icon("circle-dot", at - 9.0, middle - 9.0, 18.0, theme::TEXT_3);
        }
    }
}
