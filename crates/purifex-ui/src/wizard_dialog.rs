//! The window that walks through getting rid of an app: uninstall, look for what it left, remove
//! it, done. One window for the whole way, with the steps drawn at its top. The list of traces
//! (step three) is the traces window; the other steps are made here. Which step it is on is read
//! from the model, never kept apart.

use purifex_domain::apps::size_text;
use purifex_domain::draw::Rect;
use purifex_domain::prep_step::PrepStep;
use purifex_domain::search_step::SearchStep;
use purifex_domain::view::{Action, Model, Removed, Wizard};

use crate::canvas::Canvas;
use crate::dialog::{Btn, Busy, Check, DialogView};
use crate::theme::{self, Tone};

/// The steps, in order.
const LABELS: [&str; 4] = ["Desinstalar", "Buscar restos", "Quitar restos", "Listo"];
/// The room the steps take at the top of the window.
pub(crate) const STEPS_H: f32 = 64.0;

/// Which step the window is on (0 to 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Steps(pub usize);

fn button(label: &str, icon: &'static str, primary: bool, action: Action) -> Btn {
    Btn {
        label: label.into(),
        icon,
        primary,
        action: Some(action),
    }
}

/// The step a model is on, when the wizard is open and it is not the list of traces (that one is
/// the traces window, which only needs to know it is step three).
pub(crate) fn view(m: &Model) -> Option<DialogView> {
    let wizard = m.wizard.as_ref()?;
    if m.confirm.is_some() {
        return None;
    }
    let app = wizard.app.as_str();
    let listing = m.traces.is_some() && m.traces_open;
    let (step, title, body, buttons) = if let Some(removing) = &m.removing {
        removing_step(&removing.app)
    } else if let Some(done) = &wizard.done {
        (
            3,
            format!("Listo: {app}"),
            done_body(m, *done),
            done_buttons(m, wizard),
        )
    } else if let Some(preparing) = &m.preparing {
        preparing_step(app, preparing.forced)
    } else if let Some(id) = &wizard.left_installed {
        left_installed_step(app, id)
    } else if m.waiting {
        waiting_step(app)
    } else if m.finding.is_some() {
        finding_step(app)
    } else if listing {
        return None;
    } else if m.traces.is_some() {
        nothing_left_step(app)
    } else {
        ask_step(app)
    };
    let body = match &m.error {
        Some(error) => format!("{body} Problema: {error}"),
        None => body,
    };
    let busy = busy_of(m, wizard);
    let view = window(step, title, body, buttons);
    // The spinner takes the place of the icon.
    let icon = if busy == Busy::Spinner { "" } else { view.icon };
    Some(DialogView { busy, icon, ..view })
}

/// The sign of what is going on, if the window waits for something.
fn busy_of(m: &Model, wizard: &Wizard) -> Busy {
    if let Some(removing) = &m.removing {
        return Busy::Progress {
            done: removing.done,
            total: removing.total,
            bytes_done: removing.bytes_done,
        };
    }
    if wizard.done.is_some() || wizard.left_installed.is_some() {
        return Busy::None;
    }
    if let Some(preparing) = &m.preparing {
        let part = |step: PrepStep| Check {
            label: step.label(),
            icon: step.icon(),
            done: preparing.done.contains(&step),
        };
        return Busy::Checklist(PrepStep::ALL.map(part).to_vec());
    }
    if m.waiting {
        return Busy::Spinner;
    }
    if m.finding.is_some() {
        let place = |step: SearchStep| Check {
            label: step.label(),
            icon: step.icon(),
            done: m.search_steps.contains(&step),
        };
        return Busy::Checklist(SearchStep::ALL.map(place).to_vec());
    }
    Busy::None
}

/// Every step of the way is as wide as the list of traces, so the window does not jump.
pub(crate) const WIDTH: f32 = 900.0;

type Step = (usize, String, String, Vec<Btn>);

/// No buttons: it cannot be stopped halfway. Closing the window hides it and it goes on.
fn removing_step(app: &str) -> Step {
    (
        2,
        format!("Quitando restos de {app}"),
        "Se mueven a la cuarentena; desde ahí se pueden devolver.".to_string(),
        vec![],
    )
}

fn preparing_step(app: &str, forced: bool) -> Step {
    let before = if forced {
        "quitar sin su desinstalador a"
    } else {
        "abrir el desinstalador de"
    };
    (
        0,
        format!("Preparando {app}"),
        format!("Antes de {before} {app}, Purifex guarda lo necesario para encontrar sus restos y pide a Windows un punto de restauración. Puede tardar un momento."),
        vec![button("Ocultar", "x", false, Action::CloseWizard)],
    )
}

fn waiting_step(app: &str) -> Step {
    (
        0,
        format!("Desinstalando {app}"),
        format!("Termina el desinstalador en su ventana. Purifex sigue solo cuando {app} desaparezca de la lista."),
        vec![
            button("Ocultar", "x", false, Action::CloseWizard),
            button(
                "Dejar de esperar",
                "circle-stop",
                false,
                Action::StopWaiting,
            ),
        ],
    )
}

fn left_installed_step(app: &str, id: &str) -> Step {
    (
        0,
        format!("{app} sigue instalada"),
        "El desinstalador se cerró sin quitarla. ¿La cancelaste? Si todavía está abierto, termínalo: Purifex sigue solo cuando la app desaparezca.".to_string(),
        vec![
            button("Cancelar", "x", false, Action::CloseWizard),
            button(
                "Volver a intentar",
                "refresh-cw",
                true,
                Action::RetryUninstall(id.into()),
            ),
        ],
    )
}

fn finding_step(app: &str) -> Step {
    (
        1,
        format!("Buscando lo que dejó {app}…"),
        "Mirando carpetas, accesos, tareas programadas y claves del registro. No se borra nada al buscar.".to_string(),
        vec![button("Ocultar", "x", false, Action::CloseWizard)],
    )
}

/// Searched, and there was nothing to remove.
fn nothing_left_step(app: &str) -> Step {
    (
        3,
        format!("{app} no dejó restos"),
        "No se encontró nada que quitar. Si crees que debería haber algo, prueba otro modo de búsqueda (Avanzado) y busca otra vez.".to_string(),
        vec![
            button("Buscar otra vez", "search", false, Action::FindTraces(app.into())),
            button("Cerrar", "x", true, Action::CloseWizard),
        ],
    )
}

/// The uninstaller is not being waited for and nothing was searched: ask whether it is done.
fn ask_step(app: &str) -> Step {
    (
        0,
        format!("¿Ya desinstalaste {app}?"),
        format!("Purifex ya no espera al desinstalador. Si {app} ya no está instalada, busca lo que dejó."),
        vec![
            button("Cerrar", "x", false, Action::CloseWizard),
            button("Buscar restos", "search", true, Action::FindTraces(app.into())),
        ],
    )
}

fn window(step: usize, title: String, body: String, buttons: Vec<Btn>) -> DialogView {
    DialogView {
        width: WIDTH,
        icon: if step == 3 { "circle-check" } else { "trash-2" },
        tone: if step == 3 { Tone::Green } else { Tone::Amber },
        title,
        body,
        buttons,
        cancel: Action::CloseWizard,
        steps: Some(Steps(step)),
        ..DialogView::default()
    }
}

/// What the removal did, and what is still worth doing about it.
fn done_body(m: &Model, done: Removed) -> String {
    let count = match done.removed {
        1 => "1 resto".to_string(),
        n => format!("{n} restos"),
    };
    let mut text = format!("{count} a la cuarentena");
    if done.bytes > 0 {
        let size = size_text(Some(done.bytes.div_ceil(1024)));
        text.push_str(&format!(" ({size})"));
    }
    if done.failed > 0 {
        text.push_str(&format!(", {} no se pudieron quitar", done.failed));
    }
    text.push_str(". Si algo hacía falta, «Devolver todo» lo pone otra vez en su sitio.");
    if m.in_use.is_some() {
        text.push_str(" Hay archivos que un programa tiene abiertos: puedes dejar que Windows los borre al reiniciar.");
    }
    if m.running.is_some() {
        text.push_str(" Quedan programas de la app abiertos: ciérralos para soltar sus archivos.");
    }
    text
}

fn done_buttons(m: &Model, wizard: &Wizard) -> Vec<Btn> {
    let app = wizard.app.clone();
    let mut buttons = Vec::new();
    if m.running.is_some() {
        buttons.push(button(
            "Cerrar programas",
            "x",
            false,
            Action::AskCloseProcesses(app.clone()),
        ));
    }
    if m.in_use.is_some() {
        buttons.push(button(
            "Borrar al reiniciar",
            "trash-2",
            false,
            Action::AskDeleteAtReboot(app.clone()),
        ));
    }
    buttons.push(button(
        "Devolver todo",
        "history",
        false,
        Action::RestoreApp(app),
    ));
    buttons.push(button("Cerrar", "circle-check", true, Action::CloseWizard));
    buttons
}

/// The four steps across the top of the window: the ones done are lit and ticked, the current one
/// is lit, the rest are dim.
pub(crate) fn draw_steps(c: &mut Canvas, rect: Rect, steps: Steps) {
    let cell = rect.w / LABELS.len() as f32;
    for (i, label) in LABELS.iter().enumerate() {
        let (x, y) = (rect.x + cell * i as f32, rect.y + 16.0);
        let reached = i <= steps.0;
        let color = if reached {
            theme::ACCENT
        } else {
            theme::TEXT_3
        };
        let dot = Rect::new(x + 24.0, y + 2.0, 24.0, 24.0);
        if i < steps.0 || steps.0 == LABELS.len() - 1 && i == steps.0 {
            c.icon("circle-check", dot.x, dot.y, 24.0, color);
        } else {
            c.stroke(dot, 12.0, 1.5, color);
            c.text_in(
                dot.x + 8.0,
                dot,
                &(i + 1).to_string(),
                theme::mono(11.5, color).bold(),
            );
        }
        c.text(
            x + 56.0,
            y + 5.0,
            label,
            theme::mono(12.0, if reached { theme::TEXT } else { theme::TEXT_3 }),
        );
    }
    c.line(
        rect.x,
        rect.y + STEPS_H - 8.0,
        rect.right(),
        rect.y + STEPS_H - 8.0,
        theme::LINE,
    );
}

#[cfg(test)]
mod tests {
    use purifex_domain::draw::Op;
    use purifex_domain::view::Confirm;

    use super::*;
    use crate::canvas::testing::FakeText;

    fn model(wizard: Wizard) -> Model {
        Model {
            wizard: Some(wizard),
            ..Model::default()
        }
    }

    fn step_of(m: &Model) -> Option<usize> {
        view(m).and_then(|v| v.steps).map(|s| s.0)
    }

    #[test]
    fn each_state_of_the_removal_is_its_own_step_and_the_list_of_traces_is_left_to_its_window() {
        let mut m = model(Wizard::new("Zed"));
        // Nothing going on and nothing found: the person is asked to look for the traces.
        assert_eq!(step_of(&m), Some(0));
        m.waiting = true;
        let waiting = view(&m).unwrap();
        assert_eq!(waiting.steps, Some(Steps(0)));
        assert_eq!(waiting.busy, Busy::Spinner);
        assert!(waiting
            .buttons
            .iter()
            .any(|b| b.action == Some(Action::StopWaiting)));
        m.waiting = false;
        m.finding = Some("Zed".into());
        assert_eq!(step_of(&m), Some(1));
        m.finding = None;
        m.traces = Some(purifex_domain::cleanup_log::CleanReport {
            app: "Zed".into(),
            ..Default::default()
        });
        assert_eq!(
            step_of(&m),
            Some(3),
            "searched and found nothing: it is over"
        );
        m.traces = Some(purifex_domain::cleanup_log::CleanReport {
            app: "Zed".into(),
            proposed: vec![Default::default()],
            ..Default::default()
        });
        m.traces_open = true;
        assert!(view(&m).is_none(), "step 3 is the traces window");
    }

    #[test]
    fn an_uninstaller_that_left_the_app_installed_offers_to_try_again_or_to_cancel() {
        let mut m = model(Wizard {
            left_installed: Some("HKLM64:Zed".into()),
            ..Wizard::new("Zed")
        });
        m.waiting = true;
        let v = view(&m).unwrap();
        assert_eq!(v.title, "Zed sigue instalada");
        assert_eq!(v.busy, Busy::None, "nothing spins");
        let actions: Vec<_> = v.buttons.iter().filter_map(|b| b.action.clone()).collect();
        assert_eq!(
            actions,
            [
                Action::CloseWizard,
                Action::RetryUninstall("HKLM64:Zed".into())
            ]
        );
    }

    #[test]
    fn every_step_of_the_way_is_as_wide_as_the_list_of_traces() {
        let wizard = || Wizard::new("Zed");
        let report = |proposed| purifex_domain::cleanup_log::CleanReport {
            app: "Zed".into(),
            proposed,
            ..Default::default()
        };
        let mut states = vec![model(wizard())];
        let mut waiting = model(wizard());
        waiting.waiting = true;
        let mut finding = model(wizard());
        finding.finding = Some("Zed".into());
        let mut nothing = model(wizard());
        nothing.traces = Some(report(vec![]));
        let ended = model(Wizard {
            done: Some(Removed {
                removed: 1,
                failed: 0,
                bytes: 0,
            }),
            ..wizard()
        });
        let left = model(Wizard {
            left_installed: Some("HKLM64:Zed".into()),
            ..wizard()
        });
        states.extend([waiting, finding, nothing, ended, left]);
        for m in &states {
            assert_eq!(view(m).unwrap().width, 900.0);
        }
        let listed = report(vec![Default::default()]);
        let list = crate::traces_dialog::traces_view(&model(wizard()), &listed);
        assert_eq!(list.width, 900.0);
    }

    #[test]
    fn the_end_says_in_figures_what_went_to_the_quarantine_and_what_did_not() {
        let body = |removed, failed, bytes| {
            done_body(
                &Model::default(),
                Removed {
                    removed,
                    failed,
                    bytes,
                },
            )
        };
        let all = body(14, 2, 642 * 1024 * 1024);
        assert!(
            all.starts_with("14 restos a la cuarentena (642 MB), 2 no se pudieron quitar."),
            "{all}"
        );
        assert!(body(1, 0, 0).starts_with("1 resto a la cuarentena. "));
        assert!(!all.contains("liberad"), "nothing is freed yet");
    }

    #[test]
    fn while_removing_the_window_is_on_step_three_with_a_bar_and_no_buttons() {
        let mut m = model(Wizard::new("Zed"));
        m.removing = Some(purifex_domain::view::Removing {
            app: "Zed".into(),
            done: 8,
            total: 14,
            bytes_done: 512 * 1024 * 1024,
            bytes_total: 642 * 1024 * 1024,
        });
        let v = view(&m).unwrap();
        assert_eq!(v.steps, Some(Steps(2)));
        assert!(v.buttons.is_empty());
        let mut c = Canvas::new(&FakeText, None);
        crate::dialog::draw(&mut c, &v, 1.0, (1440.0, 900.0), 0.0);
        let ops = c.finish().0.ops;
        let said = |part: &str| {
            ops.iter()
                .any(|o| matches!(o, Op::Text { text, .. } if text.contains(part)))
        };
        assert!(said("8 de 14") && said("512 MB"));
    }

    #[test]
    fn while_searching_the_window_lists_the_four_places_with_what_is_done() {
        let mut m = model(Wizard::new("Zed"));
        m.finding = Some("Zed".into());
        m.search_steps = vec![SearchStep::Folders, SearchStep::Files];
        let Busy::Checklist(places) = view(&m).unwrap().busy else {
            panic!("a checklist");
        };
        assert_eq!(
            places.iter().map(|p| p.done).collect::<Vec<_>>(),
            [true, true, false, false]
        );
    }

    #[test]
    fn the_spinner_takes_the_place_of_the_icon_and_stays_inside_its_box() {
        let mut m = model(Wizard::new("Zed"));
        m.waiting = true;
        let v = view(&m).unwrap();
        let mut c = Canvas::new(&FakeText, None);
        let size = (1440.0, 900.0);
        crate::dialog::draw(&mut c, &v, 1.0, size, 0.0);
        let ops = c.finish().0.ops;
        // The heading's box is the only one of 40 by 40.
        let boxed = ops
            .iter()
            .find_map(|op| match *op {
                Op::Stroke { rect, .. } if rect.w == 40.0 && rect.h == 40.0 => Some(rect),
                _ => None,
            })
            .expect("the icon box");
        let inside = |x: f32, y: f32| {
            x >= boxed.x && x <= boxed.right() && y >= boxed.y && y <= boxed.bottom()
        };
        let mut spokes = 0;
        for op in &ops {
            match *op {
                Op::Line {
                    x1,
                    y1,
                    x2,
                    y2,
                    width: 2.0,
                    ..
                } => {
                    spokes += 1;
                    assert!(inside(x1, y1) && inside(x2, y2), "{op:?}");
                }
                Op::Icon { x, y, .. } => assert!(!inside(x, y), "{op:?}"),
                _ => {}
            }
        }
        assert_eq!(spokes, 12);
    }

    #[test]
    fn while_preparing_the_window_lists_each_part_with_what_is_done() {
        let mut m = model(Wizard::new("Zed"));
        m.preparing = Some(purifex_domain::view::Preparing {
            forced: false,
            app: "Zed".into(),
            done: vec![PrepStep::Registry],
        });
        let v = view(&m).unwrap();
        assert_eq!(v.steps, Some(Steps(0)));
        let Busy::Checklist(parts) = v.busy else {
            panic!("a checklist");
        };
        assert_eq!(
            parts.iter().map(|p| p.done).collect::<Vec<_>>(),
            [true, false]
        );
    }

    #[test]
    fn the_last_step_offers_what_is_left_to_do_and_a_question_goes_first() {
        let mut m = model(Wizard {
            app: "Zed".into(),
            done: Some(Removed {
                removed: 3,
                failed: 0,
                bytes: 0,
            }),
            left_installed: None,
        });
        m.in_use = Some(purifex_domain::view::InUse {
            app: "Zed".into(),
            items: 1,
        });
        let v = view(&m).unwrap();
        assert_eq!(v.steps, Some(Steps(3)));
        let actions: Vec<_> = v.buttons.iter().filter_map(|b| b.action.clone()).collect();
        for wanted in [
            Action::AskDeleteAtReboot("Zed".into()),
            Action::RestoreApp("Zed".into()),
            Action::CloseWizard,
        ] {
            assert!(actions.contains(&wanted), "{wanted:?}");
        }
        assert!(v.body.contains("al reiniciar"));
        m.confirm = Some(Confirm::DeleteAtReboot("Zed".into()));
        assert!(
            view(&m).is_none(),
            "the question is asked over the window, not under it"
        );
        assert!(view(&Model::default()).is_none());
    }
}
