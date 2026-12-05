//! The questions before getting rid of an app: with its own uninstaller or, when that one
//! cannot be used, by force.

use purifex_domain::apps::InstalledApp;
use purifex_domain::view::{Action, Model};

use crate::dialog::confirm_view;
use crate::dialog_view::{Btn, DialogView};

const UNINSTALL_BODY: &str = "1. Copia de seguridad del registro y punto de restauración.\n2. Se abre el desinstalador de {app}.\n3. Purifex busca lo que dejó.\n4. Lo quita a una cuarentena de la que se puede devolver.";
const ONE_PERMISSION: &str = "Windows te pedirá permiso una vez.";

/// The question before an app's own uninstaller starts.
pub(crate) fn view(m: &Model, id: &str) -> DialogView {
    let name = m
        .apps
        .iter()
        .flatten()
        .find(|a| a.id == id)
        .map_or(id, |a| a.name.as_str());
    if let Some(why) = &m.uninstall_blocked {
        return blocked_view(name, why, id);
    }
    let admin = m.elevated != Some(false);
    let mut view = confirm_view(
        format!("Desinstalar {name}"),
        &UNINSTALL_BODY.replace("{app}", name),
        "Desinstalar y limpiar",
        if admin { "trash-2" } else { "shield-check" },
    );
    if !admin {
        view.note = ONE_PERMISSION;
    }
    if m.uninstall_refused {
        refused(&mut view, m, id);
    }
    view
}

/// Windows was not given the permission: why it matters, and the way to go on without it.
fn refused(view: &mut DialogView, m: &Model, id: &str) {
    view.width = 760.0;
    view.body = m.error.clone().unwrap_or_default();
    let without = Btn {
        label: "Desinstalar sin limpiar a fondo".into(),
        icon: "trash-2",
        primary: false,
        action: Some(Action::UninstallUnelevated(id.to_string())),
    };
    view.buttons.insert(1, without);
}

/// The uninstaller is gone: why, and the forced uninstall in the place of «Desinstalar».
fn blocked_view(name: &str, why: &str, id: &str) -> DialogView {
    let mut view = confirm_view(
        format!("No se puede desinstalar {name}"),
        why,
        "Desinstalación forzada",
        "zap",
    );
    if let Some(forced) = view.buttons.last_mut() {
        forced.action = Some(Action::AskForceUninstall(id.to_string()));
    }
    view
}

/// The question before a forced uninstall: what it does and when it is for.
pub(crate) fn forced(m: &Model, id: &str) -> DialogView {
    let app = m.apps.iter().flatten().find(|a| a.id == id);
    let name = app.map_or(id, |a| a.name.as_str());
    let needs = m.elevated == Some(false) && app.is_some_and(InstalledApp::entry_needs_admin);
    let mut view = confirm_view(
        format!("¿Desinstalación forzada de {name}?"),
        "No se usa su desinstalador: se quita su entrada del registro (con copia, se puede devolver) y Purifex busca lo que dejó para que lo quites. Sus archivos siguen donde están hasta que los quites tú; una carpeta suya en tu carpeta personal o de más de 500 MB saldrá desmarcada. Úsala solo si el desinstalador de la app falla o ya no existe.",
        "Forzar",
        if needs { "shield-check" } else { "zap" },
    );
    if needs {
        view.note = ONE_PERMISSION;
    }
    view
}

#[cfg(test)]
mod tests {
    use purifex_domain::view::Confirm;

    use super::*;
    use crate::dialog::view as dialog_view_of;

    #[test]
    fn the_question_says_the_four_things_that_happen_and_warns_of_the_one_permission() {
        let mut m = Model {
            confirm: Some(Confirm::Uninstall("HKLM64:Zed".into())),
            elevated: Some(false),
            ..Model::default()
        };
        let v = dialog_view_of(&m).unwrap();
        assert_eq!(v.body.lines().count(), 4);
        assert_eq!(v.note, ONE_PERMISSION);
        let yes = v.buttons.last().unwrap();
        assert_eq!(
            (yes.label.as_str(), yes.icon),
            ("Desinstalar y limpiar", "shield-check")
        );
        m.elevated = Some(true);
        let v = dialog_view_of(&m).unwrap();
        assert_eq!(v.note, "");
        assert_eq!(v.buttons.last().unwrap().icon, "trash-2");
        (m.uninstall_refused, m.error) = (true, Some("Sin permiso.".into()));
        let v = dialog_view_of(&m).unwrap();
        assert_eq!(v.body, "Sin permiso.");
        let actions: Vec<_> = v.buttons.iter().filter_map(|b| b.action.clone()).collect();
        assert!(actions.contains(&Action::UninstallUnelevated("HKLM64:Zed".into())));
        assert!(
            actions.contains(&Action::Confirm),
            "Windows can be asked again"
        );
    }

    #[test]
    fn without_its_uninstaller_the_question_offers_the_forced_uninstall_instead() {
        let m = Model {
            confirm: Some(Confirm::Uninstall("HKLM64:Vecina".into())),
            uninstall_blocked: Some("No está en su sitio.".into()),
            ..Model::default()
        };
        let v = dialog_view_of(&m).unwrap();
        assert_eq!(v.body, "No está en su sitio.");
        let actions: Vec<_> = v.buttons.iter().filter_map(|b| b.action.clone()).collect();
        assert_eq!(
            actions,
            [
                Action::CancelConfirm,
                Action::AskForceUninstall("HKLM64:Vecina".into())
            ]
        );
    }

    #[test]
    fn forcing_an_app_of_the_whole_computer_warns_of_the_permission_and_one_of_the_user_does_not() {
        let app = |id: &str| InstalledApp {
            id: id.into(),
            name: "Zed".into(),
            ..Default::default()
        };
        for (id, warns) in [("HKLM64:Zed", true), ("HKCU:Zed", false)] {
            let m = Model {
                apps: Some(vec![app(id)]),
                elevated: Some(false),
                ..Model::default()
            };
            let v = forced(&m, id);
            assert_eq!(v.note == ONE_PERMISSION, warns, "{id}");
        }
    }
}
