//! The window of traces left by an uninstalled app: what it says, and the rows it lists,
//! grouped (files and folders, registry) with what proves each one. The list that is shown
//! is the domain's (`CleanReport::listed`), the same one the marks refer to.

use purifex_domain::app_traces::{Trace, TraceGroup};
use purifex_domain::apps::size_text;
use purifex_domain::cleanup_log::CleanReport;
use purifex_domain::scan_mode::ScanMode;
use purifex_domain::trace_text::Counts;
use purifex_domain::view::{Action, Model};

use crate::dialog::{Btn, DialogView, Row};
use crate::theme::Tone;
use crate::wizard_dialog::Steps;

const QUARANTINE_NOTE: &str = "Los restos se mueven a una cuarentena (las claves del registro se guardan antes) y quedan en el historial, donde puedes devolverlos. Incluye datos tuyos de la app, como ajustes y partidas guardadas.";

pub(crate) fn traces_view(m: &Model, report: &CleanReport) -> DialogView {
    let rows = trace_rows(m, report);
    let name = report.app.clone();
    let all_checked = rows.iter().all(|r| r.checked || r.locked);
    DialogView {
        width: crate::wizard_dialog::WIDTH,
        icon: "trash-2",
        tone: Tone::Amber,
        title: format!("Restos de {name}"),
        body: traces_body(m, report),
        rows,
        aside: Some(Btn {
            label: if all_checked {
                "Quitar marcas".into()
            } else {
                "Marcar todo".into()
            },
            icon: "list-checks",
            primary: false,
            action: Some(Action::SelectTraces(!all_checked)),
        }),
        corner: corner_buttons(m, report),
        buttons: buttons(m, report),
        footer: if report.still_installed {
            ""
        } else {
            QUARANTINE_NOTE
        },
        note: "",
        cancel: Action::CloseTraces,
        steps: Some(Steps(if report.still_installed { 0 } else { 2 })),
        busy: crate::dialog::Busy::None,
    }
}

/// The buttons: while the app is still installed the way forward is to uninstall it (the
/// traces are looked for when it is gone); afterwards, to remove the traces.
fn buttons(m: &Model, report: &CleanReport) -> Vec<Btn> {
    let name = report.app.clone();
    let close = Btn {
        label: "Cerrar".into(),
        icon: "x",
        primary: false,
        action: Some(Action::CloseTraces),
    };
    if report.still_installed {
        // Uninstalling is offered only for the app the assistant was asked about.
        if m.wizard.as_ref().is_some_and(|w| !report.is_about(&w.app)) {
            return vec![close];
        }
        let id = m
            .apps
            .iter()
            .flatten()
            .find(|a| a.name == name)
            .map(|a| a.id.clone());
        let uninstall = Btn {
            label: "Desinstalar y limpiar".into(),
            icon: "trash-2",
            primary: true,
            action: id.map(Action::AskUninstall),
        };
        return vec![close, uninstall];
    }
    let listed = report.listed();
    if !listed.is_empty() && listed.iter().all(|t| !m.can_remove(t)) {
        // Nothing here can go without the permission: asking for it is the way forward.
        let restart = Btn {
            label: "Reiniciar como administrador".into(),
            icon: "shield-check",
            primary: true,
            action: Some(Action::AskRestartAsAdmin(report.app.clone())),
        };
        return vec![close, restart];
    }
    vec![close, remove_button(m, report)]
}

/// The one way to remove: what is checked, with how much of it there is.
fn remove_button(m: &Model, report: &CleanReport) -> Btn {
    let checked: Vec<_> = report
        .listed()
        .into_iter()
        .filter(|t| m.can_remove(t) && !m.unchecked.contains(&t.key()))
        .collect();
    let bytes: u64 = checked.iter().map(|t| t.bytes).sum();
    let count = match checked.len() {
        0 => None,
        1 => Some("Quitar 1 resto".to_string()),
        n => Some(format!("Quitar {n} restos")),
    };
    Btn {
        action: count
            .is_some()
            .then(|| Action::CleanChecked(report.app.clone())),
        label: match count {
            None => "Marca algo para quitar".into(),
            Some(count) if bytes == 0 => count,
            Some(count) => format!("{count} ({})", size_text(Some(bytes.div_ceil(1024)))),
        },
        icon: "trash-2",
        primary: true,
    }
}

/// What sits beside the title: the mode of the search, and the way out for the traces that
/// only an administrator can remove.
fn corner_buttons(m: &Model, report: &CleanReport) -> Vec<Btn> {
    let mode = Btn {
        label: format!("Modo: {}", m.scan_mode.label()),
        icon: "sliders-horizontal",
        primary: false,
        action: Some(Action::SetScanMode(m.scan_mode.next())),
    };
    let close = m.running.as_ref().map(|r| Btn {
        label: format!("Cerrar programas ({})", r.names.len()),
        icon: "x",
        primary: false,
        action: Some(Action::AskCloseProcesses(r.app.clone())),
    });
    let at_reboot = m.in_use.as_ref().map(|in_use| Btn {
        label: "Borrar al reiniciar".into(),
        icon: "trash-2",
        primary: false,
        action: Some(Action::AskDeleteAtReboot(in_use.app.clone())),
    });
    std::iter::once(mode)
        .chain(restart_button(m, report))
        .chain(at_reboot)
        .chain(close)
        .collect()
}

/// The way out for the traces that only an administrator can remove.
fn restart_button(m: &Model, report: &CleanReport) -> Option<Btn> {
    (report.needing_admin() > 0 && m.elevated == Some(false)).then(|| Btn {
        label: "Reiniciar como administrador".into(),
        icon: "shield-check",
        primary: false,
        action: Some(Action::AskRestartAsAdmin(report.app.clone())),
    })
}

/// What the window says above the list; when the search was cut short, that too.
fn traces_body(m: &Model, report: &CleanReport) -> String {
    // Something went wrong with this list: that is what has to be read.
    if let Some(error) = &m.error {
        return format!("Problema: {error}");
    }
    if report.still_installed {
        return format!(
            "{} sigue instalada, así que esto aún no son restos: lo usa la propia app. Pulsa «Desinstalar y limpiar»: se abre su desinstalador y, cuando termine, Purifex busca lo que deje y te lo muestra para quitarlo.",
            report.app
        );
    }
    let mut body = "Esto es lo que quedó después de desinstalar. Está marcado lo que se va a quitar: desmarca lo que quieras conservar.".to_string();
    if m.scan_mode == ScanMode::Safe {
        body.push_str(" Modo Seguro: solo se muestra lo que apunta a la carpeta de la app; lo que se reconoce por el nombre queda fuera.");
    }
    if m.scan_mode == ScanMode::Advanced {
        body.push_str(" Modo Avanzado: incluye lo que solo se parece por el nombre, marcado «posible» y sin marcar: míralo antes de quitarlo.");
    }
    if report.incomplete {
        body.push_str(" La búsqueda se cortó por tiempo y puede faltar algo: pulsa «Buscar otra vez» para completarla.");
    }
    if !report.not_read.is_empty() {
        body.push_str(&format!(
            " No se pudo mirar en: {}. Pulsa «Buscar otra vez».",
            report.not_read.join("; ")
        ));
    }
    if let Some(note) = report.other_users_note() {
        body.push(' ');
        body.push_str(&note);
    }
    let admin = report.needing_admin();
    if admin > 0 && m.elevated == Some(false) {
        body.push_str(&format!(
            " {admin} de estos restos solo los quita un administrador: sin él se quitan los demás y estos se quedan."
        ));
    }
    body
}

/// The rows the window lists, grouped: the first row of each group carries its heading.
fn trace_rows(m: &Model, report: &CleanReport) -> Vec<Row> {
    let mut previous = None;
    report
        .listed()
        .into_iter()
        .map(|t| {
            let group = t.group();
            let heading = (previous != Some(group)).then(|| group_heading(report, group));
            previous = Some(group);
            Row {
                heading,
                label: t.location.clone(),
                detail: match m.stuck.iter().find(|(key, _)| *key == t.key()) {
                    Some((_, why)) => format!("no se pudo quitar: {why}"),
                    None => row_detail(t, m.elevated == Some(false)),
                },
                size: if t.bytes > 0 {
                    size_text(Some(t.bytes / 1024))
                } else {
                    String::new()
                },
                user_data: t.user_data,
                checked: m.can_remove(t) && !m.unchecked.contains(&t.key()),
                locked: !m.can_remove(t),
                toggle: Action::ToggleTrace(t.key()),
            }
        })
        .collect()
}

/// «Archivos y carpetas (7) · 196 MB», «Registro (10)» or «Tareas programadas (1)»: how many
/// there are of the group in the whole report, not only in the list.
fn group_heading(report: &CleanReport, group: TraceGroup) -> String {
    let of_group = report.proposed.iter().filter(|t| t.group() == group);
    let counts = Counts::of(of_group);
    match group {
        TraceGroup::Registry => format!("Registro ({})", counts.registry),
        TraceGroup::Tasks => format!("Tareas programadas ({})", counts.tasks),
        TraceGroup::Files => format!(
            "Archivos y carpetas ({}) · {}",
            counts.files,
            size_text(Some(counts.bytes.div_ceil(1024)))
        ),
    }
}

/// What proves the trace is the app's, which value it is if it is a registry value, and
/// that it needs an administrator when the program is not one.
fn row_detail(t: &Trace, without_admin: bool) -> String {
    let proof = t.evidence.label();
    let mut detail = match &t.value {
        Some(value) => format!("{proof} · valor: {value}"),
        None => proof.to_string(),
    };
    if without_admin && t.needs_admin() {
        detail.push_str(" · requiere administrador");
    }
    detail
}

#[cfg(test)]
mod tests {
    use purifex_domain::view::Wizard;

    use super::*;

    #[test]
    fn uninstalling_is_never_offered_for_an_app_other_than_the_one_of_the_assistant() {
        let report = CleanReport {
            app: "Fex Sonda Vecina".into(),
            still_installed: true,
            ..Default::default()
        };
        let labels = |asked: &str| -> Vec<String> {
            let model = Model {
                wizard: Some(Wizard::new(asked)),
                ..Model::default()
            };
            buttons(&model, &report)
                .into_iter()
                .map(|b| b.label)
                .collect()
        };
        assert_eq!(labels("Fex Sonda"), ["Cerrar"]);
        assert_eq!(
            labels("fex sonda vecina"),
            ["Cerrar", "Desinstalar y limpiar"]
        );
    }
}
