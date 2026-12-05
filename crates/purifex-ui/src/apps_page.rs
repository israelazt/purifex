//! The apps page: the installed apps, each with a button that asks to uninstall it,
//! a search, and a panel for the traces of an app that was uninstalled. The questions
//! and the list of traces are dialogs (`dialog`); what may be removed is decided in
//! the domain (`app_traces`). This only shows and asks.

use purifex_domain::app_list::{AppSort, AppView};
use purifex_domain::apps::InstalledApp;
use purifex_domain::cleanup_log::CleanReport;
use purifex_domain::draw::Rect;
use purifex_domain::trace_text::Counts;
use purifex_domain::view::{Action, Model};

use crate::apps_detail::{app_detail, DETAIL_H};
use crate::apps_filters::{app_filters, hidden_note};
use crate::apps_row::{app_row, row_height, CHECK_W};
use crate::backups_panel::backups_panel;
use crate::batch_panel::batch_panel;
use crate::canvas::Canvas;
use crate::drivers_page::search_box;
use crate::in_use_panel::in_use_panel;
use crate::monitor_panel::monitor_panel;
use crate::page;
use crate::quarantine_panel::quarantine_panel;
use crate::running_panel::running_panel;
use crate::theme::{self, Tone};
use crate::widgets::{button, button_width, panel};

pub(crate) fn info(c: &mut Canvas, area: Rect, text: &str) -> f32 {
    let style = theme::mono(12.5, theme::TEXT);
    let lines = c.wrap(text, &style, area.w - 56.0, Some(3));
    let h = 28.0 + lines.len() as f32 * 18.0;
    let bar = Rect::new(area.x, area.y, area.w, h);
    c.fill(bar, 8.0, Tone::Blue.fill());
    c.stroke(bar, 8.0, 1.0, Tone::Blue.border());
    c.icon(
        "circle-check",
        bar.x + 16.0,
        bar.y + 14.0,
        16.0,
        theme::BLUE,
    );
    for (i, line) in lines.iter().enumerate() {
        c.text(bar.x + 42.0, bar.y + 14.0 + i as f32 * 18.0, line, style);
    }
    h + 16.0
}

/// What the last action said and the panel of what the app uninstalled left. While the window
/// of the way is open it says both itself, and the page behind it does not compete.
fn way_notices(c: &mut Canvas, m: &Model, area: Rect, top: f32) -> f32 {
    if m.wizard.is_some() {
        return 0.0;
    }
    let mut y = top;
    if let Some(text) = &m.message {
        y += info(c, Rect::new(area.x, y, area.w, 0.0), text);
    }
    if let Some(name) = &m.uninstalled {
        y += cleanup_panel(c, m, name, area, y);
    }
    y - top
}

/// The panel of the app uninstalled from here (or seen to disappear): look for what it
/// left, and open the window with the list.
fn cleanup_panel(c: &mut Canvas, m: &Model, name: &str, area: Rect, y: f32) -> f32 {
    let report = m.traces.as_ref().filter(|r| r.app == name);
    let rect = Rect::new(area.x, y, area.w, 84.0);
    panel(c, rect);
    c.icon("trash-2", rect.x + 18.0, rect.y + 18.0, 18.0, theme::AMBER);
    c.text(
        rect.x + 46.0,
        rect.y + 16.0,
        &format!("Restos de {name}"),
        theme::sans(14.0, theme::TEXT).bold(),
    );
    c.paragraph(
        rect.x + 46.0,
        rect.y + 40.0,
        rect.w - 640.0,
        &traces_summary(m, report),
        theme::mono(12.0, theme::TEXT_2),
        Some(2),
    );
    cleanup_buttons(c, m, name, rect, report);
    rect.h + 16.0
}

/// What the panel says about the search: going on, not done yet, nothing found, or how
/// many traces and how big.
fn traces_summary(m: &Model, report: Option<&CleanReport>) -> String {
    match report {
        None if m.waiting => "Esperando a que termine el desinstalador. Puedes seguir usando Purifex: cuando la app desaparezca, busco lo que dejó.".to_string(),
        None if m.finding.is_some() => "Buscando lo que dejó…".to_string(),
        None => "Cuando el desinstalador termine, Purifex busca lo que dejó. No se borra nada al buscar.".to_string(),
        Some(r) if r.proposed.is_empty() => match r.other_users_note() {
            Some(note) => format!("No se encontraron restos. {note}"),
            None => "No se encontraron restos.".to_string(),
        },
        Some(r) => {
            let mut found = format!("Se encontraron: {}.", Counts::of(&r.proposed).to_text());
            if let Some(note) = r.other_users_note() {
                found = format!("{found} {note}");
            }
            if r.incomplete {
                format!("{found} La búsqueda se cortó por tiempo: pulsa «Buscar otra vez».")
            } else {
                found
            }
        }
    }
}

/// «Buscar restos» (disabled while a search goes on) and, when there is a list, «Ver restos».
fn cleanup_buttons(
    c: &mut Canvas,
    m: &Model,
    name: &str,
    rect: Rect,
    report: Option<&CleanReport>,
) {
    let find = if report.is_some() {
        "Buscar otra vez"
    } else {
        "Buscar restos"
    };
    let (find_w, view_w) = (
        button_width(c, "Buscar otra vez"),
        button_width(c, "Ver restos"),
    );
    let busy = m.finding.is_some();
    let x = rect.right() - 16.0 - find_w;
    if m.waiting {
        return stop_waiting_button(c, rect);
    }
    button(
        c,
        Rect::new(x, rect.y + 20.0, find_w, 44.0),
        find,
        "search",
        false,
        (!busy).then(|| Action::FindTraces(name.to_string())),
    );
    let close_w = button_width(c, "Cerrar");
    let close = Rect::new(x - 12.0 - close_w, rect.y + 20.0, close_w, 44.0);
    button(
        c,
        close,
        "Cerrar",
        "x",
        false,
        (!busy).then_some(Action::DismissLeftovers),
    );
    if report.is_some_and(|r| !r.proposed.is_empty()) {
        let view = Rect::new(close.x - 12.0 - view_w, rect.y + 20.0, view_w, 44.0);
        button(
            c,
            view,
            "Ver restos",
            "list-checks",
            true,
            Some(Action::OpenTraces),
        );
    }
}

/// While the uninstaller runs there is nothing to search yet: the only button lets go.
fn stop_waiting_button(c: &mut Canvas, rect: Rect) {
    let w = button_width(c, "Dejar de esperar");
    button(
        c,
        Rect::new(rect.right() - 16.0 - w, rect.y + 20.0, w, 44.0),
        "Dejar de esperar",
        "x",
        false,
        Some(Action::StopWaiting),
    );
}

/// A heading that orders the list by its column when clicked; the one in use is lit.
fn sort_head(c: &mut Canvas, m: &Model, head: Rect, x: f32, text: &str, sort: AppSort) {
    let active = m.app_sort == sort;
    let color = if active { theme::ACCENT } else { theme::TEXT_3 };
    let style = theme::eyebrow(color);
    let label = if active {
        format!("{text} ↓")
    } else {
        text.to_string()
    };
    let width = c.text_in(x, head, &label, style);
    c.hit(
        Rect::new(x - 4.0, head.y, width + 8.0, head.h),
        Action::SetAppSort(sort),
    );
}

/// The headings of the table; each one that is a column orders the list.
/// «registro», «carpeta Inicio»…: how the app starts with Windows, when it does.
fn starts_with(m: &Model, app: &InstalledApp) -> Option<String> {
    let kinds: Vec<&str> = m
        .startup_quick
        .iter()
        .flatten()
        .filter(|i| i.app.as_deref() == Some(app.name.as_str()))
        .map(|i| i.kind.label())
        .collect();
    (!kinds.is_empty()).then(|| format!("arranca con Windows ({})", kinds.join(", ")))
}

fn table_head(c: &mut Canvas, m: &Model, rect: Rect) {
    let head = Rect::new(rect.x, rect.y, rect.w, 48.0);
    let label = theme::eyebrow(theme::TEXT_3);
    sort_head(
        c,
        m,
        head,
        rect.x + 16.0 + CHECK_W,
        "APP Y EDITOR",
        AppSort::Name,
    );
    if m.app_view == AppView::Details {
        sort_head(c, m, head, rect.right() - 450.0, "INSTALADA", AppSort::Date);
    }
    sort_head(c, m, head, rect.right() - 330.0, "TAMAÑO", AppSort::Size);
    c.text_in(rect.right() - 220.0, head, "ACCIÓN", label);
    c.line(
        rect.x,
        rect.y + 48.0,
        rect.right(),
        rect.y + 48.0,
        theme::LINE,
    );
}

fn table(c: &mut Canvas, m: &Model, area: Rect, y: f32) -> f32 {
    let apps = m.visible_apps();
    let open = |app: &InstalledApp| m.app_selected.as_deref() == Some(app.id.as_str());
    let opened = apps.iter().filter(|a| open(a)).count() as f32;
    let row_h = row_height(m.app_view);
    let height = 48.0 + apps.len().max(1) as f32 * row_h + opened * DETAIL_H;
    let rect = Rect::new(area.x, y, area.w, height);
    panel(c, rect);
    table_head(c, m, rect);
    let mut row_y = rect.y + 48.0;
    for (i, app) in apps.iter().enumerate() {
        c.reveal(if i < 12 { 18 * i as u64 } else { 0 });
        let marked = m.marked.contains(&app.id);
        app_row(
            c,
            app,
            Rect::new(rect.x, row_y, rect.w, row_h),
            m.app_view,
            marked,
        );
        row_y += row_h;
        if open(app) {
            app_detail(
                c,
                app,
                starts_with(m, app).as_deref(),
                Rect::new(rect.x, row_y, rect.w, DETAIL_H),
            );
            row_y += DETAIL_H;
        }
    }
    c.reveal(0);
    if apps.is_empty() {
        c.text(
            rect.x + 16.0,
            rect.y + 70.0,
            "Ninguna app coincide.",
            theme::mono(12.5, theme::TEXT_3),
        );
    }
    height
}

/// When what was typed matches no installed app, it may be one that is already gone
/// (uninstalled before, or somewhere else): its traces can still be looked for.
fn already_gone(c: &mut Canvas, m: &Model, area: Rect, y: f32) -> f32 {
    let name = m.query.trim();
    if name.chars().count() < 3
        || !m.visible_apps().is_empty()
        || m.uninstalled.as_deref() == Some(name)
    {
        return 0.0;
    }
    let rect = Rect::new(area.x, y, area.w, 76.0);
    panel(c, rect);
    c.icon("trash-2", rect.x + 18.0, rect.y + 18.0, 18.0, theme::AMBER);
    let title = format!("No hay ninguna app instalada que se llame «{name}»");
    c.text(
        rect.x + 46.0,
        rect.y + 16.0,
        &title,
        theme::sans(14.0, theme::TEXT).bold(),
    );
    c.paragraph(
        rect.x + 46.0,
        rect.y + 40.0,
        rect.w - 360.0,
        "¿Ya la desinstalaste? Puedes buscar lo que dejó (no se borra nada al buscar).",
        theme::mono(12.0, theme::TEXT_2),
        Some(2),
    );
    let label = "Buscar sus restos";
    let w = button_width(c, label);
    button(
        c,
        Rect::new(rect.right() - 16.0 - w, rect.y + 16.0, w, 44.0),
        label,
        "search",
        false,
        Some(Action::FindTraces(name.to_string())),
    );
    rect.h + 16.0
}

/// Draws the page in `area` and returns the height it used.
pub fn draw(c: &mut Canvas, m: &Model, area: Rect) -> f32 {
    let mut y = area.y;
    y += page::head(
        c,
        m,
        area,
        "Desinstalador",
        "lo que cada app registró en Windows",
        "Apps",
        "Desinstala con el desinstalador oficial de cada app y, cuando termine, Purifex te muestra lo que dejó para quitarlo todo de una vez o elegir. Lo quitado va a una cuarentena de donde se puede devolver.",
    );
    if let Some(error) = &m.error {
        y += page::error_box(c, Rect::new(area.x, y, area.w, 0.0), error);
    }
    if m.apps.is_none() {
        if m.error.is_none() {
            y += page::reading(
                c,
                Rect::new(area.x, y, area.w, 60.0),
                "Leyendo las apps instaladas…",
            );
        }
        return y - area.y;
    }
    y += way_notices(c, m, area, y);
    y += batch_panel(c, m, area, y);
    y += monitor_panel(c, m, area, y);
    y += running_panel(c, m, area, y);
    y += in_use_panel(c, m, area, y);
    y += quarantine_panel(c, m, area, y);
    y += backups_panel(c, m, area, y);
    y += search_box(
        c,
        m,
        area,
        y,
        "Filtrar por nombre o editor… (si ya la desinstalaste, escribe su nombre, su carpeta o su .exe)",
    );
    y += app_filters(c, m, area, y);
    y += hidden_note(c, m, area, y);
    y += already_gone(c, m, area, y);
    y += table(c, m, area, y);
    y - area.y
}

#[cfg(test)]
mod tests {
    use purifex_domain::app_traces::{Trace, TraceKind};

    use purifex_domain::cleanup_log::CleanReport;
    use purifex_domain::draw::Op;

    use super::*;
    use crate::canvas::testing::FakeText;
    use crate::quarantine_panel::short;

    fn app(name: &str, publisher: &str) -> InstalledApp {
        InstalledApp {
            id: format!("HKLM64:{name}"),
            name: name.into(),
            publisher: Some(publisher.into()),
            version: Some("1.0".into()),
            uninstall: Some("u.exe".into()),
            size_kb: Some(2048),
            ..Default::default()
        }
    }

    fn model() -> Model {
        Model {
            apps: Some(vec![
                app("Discord", "Discord Inc."),
                app("Microsoft .NET Runtime 8", "Microsoft Corporation"),
            ]),
            ..Model::default()
        }
    }

    fn render(m: &Model) -> (Vec<String>, Vec<Action>) {
        let mut c = Canvas::new(&FakeText, None);
        draw(&mut c, m, Rect::new(0.0, 0.0, 1100.0, 0.0));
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

    fn report(n: usize) -> CleanReport {
        CleanReport {
            app: "Discord".into(),
            preview: true,
            removed: vec![],
            proposed: (0..n)
                .map(|i| Trace {
                    kind: TraceKind::Folder,
                    location: format!(r"C:\x\{i}"),
                    bytes: 4096,
                    why: "w".into(),
                    ..Default::default()
                })
                .collect(),
            failed: vec![],
            ..Default::default()
        }
    }

    #[test]
    fn each_app_can_be_uninstalled_except_the_protected_ones_which_say_so() {
        let (texts, actions) = render(&model());
        assert!(
            texts.contains(&"Desinstalar".to_string()) && texts.contains(&"No tocar".to_string())
        );
        assert!(actions.contains(&Action::AskUninstall("HKLM64:Discord".into())));
        assert!(!actions
            .iter()
            .any(|a| matches!(a, Action::AskUninstall(id) if id.contains(".NET"))));
    }

    #[test]
    fn a_batch_waiting_for_the_putting_back_says_so_instead_of_naming_an_uninstaller() {
        use purifex_domain::batch::Batch;
        let mut m = model();
        m.batch = Some(Batch::new(vec!["HKLM64:B".into()], None));
        m.restoring = Some("Discord".into());
        let (texts, actions) = render(&m);
        assert!(
            texts
                .iter()
                .any(|t| t.starts_with("Esperando a que termine")),
            "{texts:?}"
        );
        assert!(actions.contains(&Action::StopWaiting));
    }

    #[test]
    fn only_apps_that_may_be_uninstalled_have_a_check_and_checked_ones_get_the_bar() {
        use purifex_domain::batch::{Batch, BatchEntry, BatchResult};
        let (_, actions) = render(&model());
        assert!(actions.contains(&Action::ToggleMark("HKLM64:Discord".into())));
        assert!(!actions
            .iter()
            .any(|a| matches!(a, Action::ToggleMark(id) if id.contains(".NET"))));
        assert!(
            !actions.contains(&Action::AskUninstallMarked),
            "no bar until one is checked"
        );
        let mut m = model();
        m.marked = vec!["HKLM64:Discord".into()];
        let (texts, actions) = render(&m);
        assert!(texts.contains(&"1 app marcada".to_string()));
        assert!(
            actions.contains(&Action::AskUninstallMarked) && actions.contains(&Action::ClearMarks)
        );
        // Running: the only way out is to stop waiting.
        let mut batch = Batch::new(vec!["HKLM64:B".into()], None);
        batch.current = Some("Alpha".into());
        m.batch = Some(batch.clone());
        let (texts, actions) = render(&m);
        assert!(texts.contains(&"Desinstalando 1 de 1".to_string()));
        assert!(actions.contains(&Action::StopWaiting));
        assert!(
            !actions.contains(&Action::AskUninstallMarked),
            "no second batch while one runs"
        );
        // Done: each app says what became of it, and the uninstalled ones offer their traces.
        batch.queue.clear();
        batch.current = None;
        batch.total = 2;
        batch.done = vec![
            BatchEntry {
                name: "Alpha".into(),
                result: BatchResult::Uninstalled,
            },
            BatchEntry {
                name: "Beta".into(),
                result: BatchResult::Failed("sin desinstalador".into()),
            },
        ];
        m.batch = Some(batch);
        let (texts, actions) = render(&m);
        assert!(texts
            .iter()
            .any(|t| t.contains("1 de 2 apps desinstaladas")));
        assert!(actions.contains(&Action::FindTraces("Alpha".into())));
        assert!(!actions.contains(&Action::FindTraces("Beta".into())));
        assert!(actions.contains(&Action::CloseBatch));
    }

    #[test]
    fn the_page_says_it_is_reading_before_the_data_and_does_not_draw_the_questions_itself() {
        let (waiting, _) = render(&Model::default());
        assert!(waiting.iter().any(|t| t.contains("Leyendo las apps")));
        let mut m = model();
        m.confirm = Some(purifex_domain::view::Confirm::Uninstall(
            "HKLM64:Discord".into(),
        ));
        let (texts, actions) = render(&m);
        assert!(
            !texts.join(" ").contains("desinstalador oficial de esta"),
            "the question is a dialog now"
        );
        assert!(
            !actions.contains(&Action::Confirm),
            "its buttons are the dialog's"
        );
    }

    fn with_quarantine(items: usize) -> Model {
        let mut m = model();
        m.quarantine = Some(purifex_domain::quarantine::QuarantineInfo {
            items,
            bytes: 3 * 1024 * 1024,
            oldest: None,
            expired: 0,
            ..Default::default()
        });
        m
    }

    #[test]
    fn the_app_cleaned_last_can_be_put_back_with_a_button_that_names_it() {
        use purifex_domain::quarantine::Latest;
        let mut m = with_quarantine(7);
        let (_, none) = render(&m);
        assert!(!none.iter().any(|a| matches!(a, Action::RestoreApp(_))));
        m.quarantine.as_mut().unwrap().latest = Some(Latest {
            app: "Kdenlive".into(),
            items: 7,
        });
        let (texts, actions) = render(&m);
        assert!(
            texts.contains(&"DEVOLVER KDENLIVE".to_string()),
            "{texts:?}"
        );
        assert!(actions.contains(&Action::RestoreApp("Kdenlive".into())));
        assert_eq!(
            short("Un nombre de aplicación larguísimo"),
            "Un nombre de apli…"
        );
        assert_eq!(short("Kdenlive"), "Kdenlive");
    }

    #[test]
    fn what_the_quarantine_holds_is_said_with_a_button_to_empty_it_and_nothing_when_it_is_empty() {
        let (texts, actions) = render(&with_quarantine(2));
        let all = texts.join(" ");
        assert!(texts.contains(&"Cuarentena".to_string()));
        assert!(
            all.contains("guarda 2 restos (3 MB)") && all.contains("a los 7 días"),
            "{all}"
        );
        assert!(actions.contains(&Action::AskEmptyQuarantine));
        let (texts, actions) = render(&with_quarantine(0));
        assert!(!texts.contains(&"Cuarentena".to_string()));
        assert!(!actions.contains(&Action::AskEmptyQuarantine));
        let (_, unread) = render(&model());
        assert!(
            !unread.contains(&Action::AskEmptyQuarantine),
            "not read yet: nothing"
        );
    }

    #[test]
    fn the_panel_of_a_gone_app_looks_for_its_traces_and_opens_the_list_when_there_are_some() {
        let mut m = model();
        m.uninstalled = Some("Discord".into());
        let (texts, actions) = render(&m);
        assert!(texts.contains(&"Restos de Discord".to_string()));
        assert!(actions.contains(&Action::FindTraces("Discord".into())));
        assert!(
            !actions.contains(&Action::OpenTraces),
            "nothing to see before looking"
        );
        m.traces = Some(report(3));
        let (texts, actions) = render(&m);
        assert!(texts
            .join(" ")
            .contains("Archivos y carpetas: 3 · Registro: 0"));
        assert!(actions.contains(&Action::OpenTraces));
        m.traces = Some(report(0));
        let (texts, actions) = render(&m);
        assert!(texts.contains(&"No se encontraron restos.".to_string()));
        assert!(!actions.contains(&Action::OpenTraces));
    }

    #[test]
    fn a_copy_of_an_app_that_is_gone_can_be_registered_again_from_the_page() {
        let mut m = model();
        m.backups = Some(vec![purifex_domain::safeguard::BackupEntry {
            app: "Kdenlive".into(),
            key: "HKCU".into(),
            registry_copy: "kdenlive.reg".into(),
            on: None,
        }]);
        let (texts, actions) = render(&m);
        assert!(texts.iter().any(|t| t.contains("Kdenlive")));
        assert!(actions.contains(&Action::RestoreBackup("kdenlive.reg".into())));
    }

    #[test]
    fn while_the_uninstaller_runs_the_panel_waits_and_the_only_button_lets_go() {
        let mut m = model();
        m.uninstalled = Some("Discord".into());
        m.waiting = true;
        let (texts, actions) = render(&m);
        assert!(texts.join(" ").contains("Esperando a que termine"));
        assert!(actions.contains(&Action::StopWaiting));
        assert!(!actions.contains(&Action::FindTraces("Discord".into())));
    }

    #[test]
    fn what_matches_no_installed_app_may_be_one_already_gone_whose_traces_can_be_looked_for() {
        let mut m = model();
        m.query = "obs studio".into();
        let (texts, actions) = render(&m);
        assert!(texts
            .join(" ")
            .contains("No hay ninguna app instalada que se llame «obs studio»"));
        assert!(actions.contains(&Action::FindTraces("obs studio".into())));
        m.query = "discord".into();
        let (texts, actions) = render(&m);
        assert!(!texts.join(" ").contains("No hay ninguna app instalada"));
        assert!(!actions.iter().any(|a| matches!(a, Action::FindTraces(_))));
        m.query = "zz".into();
        let (_, actions) = render(&m);
        assert!(
            !actions.iter().any(|a| matches!(a, Action::FindTraces(_))),
            "too short to search safely"
        );
    }

    #[test]
    fn while_the_window_of_the_way_is_open_the_page_does_not_repeat_it() {
        let mut m = model();
        m.message = Some("Se abrió el desinstalador de Zed.".into());
        m.uninstalled = Some("Zed".into());
        m.waiting = true;
        m.wizard = Some(purifex_domain::view::Wizard::new("Zed"));
        let (texts, actions) = render(&m);
        let said = |texts: &[String]| {
            let all = texts.join(" ");
            (
                all.contains("Se abrió el desinstalador"),
                all.contains("Restos de Zed"),
            )
        };
        assert_eq!(said(&texts), (false, false));
        assert!(!actions.contains(&Action::StopWaiting));
        // Hidden, both are back, with the way to stop waiting.
        m.wizard = None;
        let (texts, actions) = render(&m);
        assert_eq!(said(&texts), (true, true));
        assert!(actions.contains(&Action::StopWaiting));
    }

    #[test]
    fn a_message_of_the_last_action_is_shown() {
        let mut m = model();
        m.message = Some("Se quitaron 2 restos de Discord".into());
        let (texts, _) = render(&m);
        assert!(texts.join(" ").contains("Se quitaron 2 restos"));
    }

    #[test]
    fn a_filter_that_hides_apps_says_how_many_and_offers_to_remove_it() {
        use purifex_domain::app_list::AppFilter;
        let (texts, actions) = render(&model());
        assert!(
            !actions.contains(&Action::ClearAppFilters),
            "nothing hidden, nothing said"
        );
        assert!(!texts.iter().any(|t| t.starts_with("Mostrando")));
        let mut m = model();
        m.app_filter = AppFilter::Store;
        let (texts, actions) = render(&m);
        assert!(
            texts
                .iter()
                .any(|t| t == "Mostrando 0 de 2 apps (filtro: Apps de Windows)"),
            "{texts:?}"
        );
        assert!(actions.contains(&Action::ClearAppFilters));
        m.app_filter = AppFilter::All;
        m.query = "disc".into();
        let (texts, _) = render(&m);
        assert!(
            texts
                .iter()
                .any(|t| t == "Mostrando 1 de 2 apps (búsqueda: «disc»)"),
            "{texts:?}"
        );
    }

    #[test]
    fn the_details_of_an_app_say_how_it_starts_with_windows() {
        use purifex_domain::startup::{StartupItem, StartupKind};
        let mut m = model();
        m.app_selected = Some("HKLM64:Discord".into());
        let (texts, _) = render(&m);
        assert!(texts.iter().any(|t| t == "no arranca con Windows"));
        m.startup_quick = Some(vec![StartupItem {
            id: "r".into(),
            name: "Discord".into(),
            command: "d.exe".into(),
            kind: StartupKind::Registry,
            place: "k".into(),
            enabled: true,
            can_toggle: true,
            needs_admin: false,
            app: Some("Discord".into()),
        }]);
        let (texts, _) = render(&m);
        assert!(
            texts.iter().any(|t| t == "arranca con Windows (registro)"),
            "{texts:?}"
        );
    }
}
