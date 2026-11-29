//! Which app a text means. A part of a name never chooses an app: «Fex Sonda» is not
//! «Fex Sonda Vecina», and taking one for the other would uninstall or clean the wrong one.

use purifex_domain::app_traces::simple;
use purifex_domain::apps::InstalledApp;
use purifex_domain::forced::{forced_app, installed_there, is_path};

use super::Cleaning;

/// Whether `q` (in lowercase) is the whole id or the whole name of the app.
fn is_exactly(app: &InstalledApp, q: &str) -> bool {
    app.id.to_lowercase() == q || app.name.to_lowercase() == q
}

/// The app that `query` names: its id or its whole name. A part of a name only suggests.
pub fn find<'a>(apps: &'a [InstalledApp], query: &str) -> Result<&'a InstalledApp, String> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Err("falta el nombre de la app".into());
    }
    if let Some(app) = apps.iter().find(|a| is_exactly(a, &q)) {
        return Ok(app);
    }
    let alike: Vec<&str> = apps
        .iter()
        .filter(|a| a.name.to_lowercase().contains(&q))
        .map(|a| a.name.as_str())
        .collect();
    match alike.as_slice() {
        [] => Err(format!("no hay ninguna app que se llame «{query}»")),
        [one] => Err(format!(
            "no hay ninguna app que se llame «{query}». ¿Querías decir «{one}»? Escribe su nombre completo"
        )),
        many => Err(format!(
            "«{query}» coincide con varias apps ({}…): escribe el nombre completo",
            many[..many.len().min(5)].join(", ")
        )),
    }
}

/// An installed app whose name holds `query`, or is held by it.
fn overlapping<'a>(all: &'a [InstalledApp], query: &str) -> Option<&'a InstalledApp> {
    let wanted = simple(query);
    if wanted.is_empty() || is_path(query) {
        return None;
    }
    all.iter().find(|app| {
        let name = simple(&app.name);
        !name.is_empty() && (name.contains(&wanted) || (name.len() >= 4 && wanted.contains(&name)))
    })
}

impl Cleaning {
    /// The last app remembered (uninstalled here, or seen to disappear) that `fits`.
    fn remembered_that(
        &self,
        fits: impl Fn(&InstalledApp) -> bool,
    ) -> Result<Option<InstalledApp>, String> {
        let Some(store) = &self.store else {
            return Ok(None);
        };
        Ok(store.remembered()?.into_iter().rev().find(|a| fits(a)))
    }

    /// The app to clean: one still installed (`true`); or one that is gone, either
    /// remembered or known only by the name the user gives, which is then searched
    /// strictly. `apps` are the listed ones; `all` is everything installed.
    pub(super) fn resolve(
        &self,
        apps: &[InstalledApp],
        all: &[InstalledApp],
        query: &str,
    ) -> Result<(InstalledApp, bool), String> {
        if let Ok(app) = find(apps, query) {
            return Ok((app.clone(), true));
        }
        let q = query.trim().to_lowercase();
        // The exact name of an app that is gone goes before any resemblance with an
        // installed one; never while something installed (even unlisted) has that name.
        if !all.iter().any(|a| is_exactly(a, &q)) {
            if let Some(app) = self.remembered_that(|a| is_exactly(a, &q))? {
                return Ok((app, false));
            }
        }
        // A name that fits something still installed is never taken for an uninstalled
        // app: its folders are in use.
        if let Some(other) = overlapping(all, query) {
            return Err(format!(
                "«{query}» coincide con una app que sigue instalada ({}): escribe su nombre completo",
                other.name
            ));
        }
        if self.store.is_none() {
            return Err("esta versión no puede limpiar restos".into());
        }
        if let Some(app) = self.remembered_that(|a| a.name.to_lowercase().contains(&q))? {
            return Ok((app, false));
        }
        // Never seen: only what the person wrote is known (a name, a folder or a `.exe`).
        // The rules of the domain still apply: what is too short, too common or too broad
        // to be safe is refused, and so is a folder that an installed app uses.
        let unknown = forced_app(query)?;
        if let Some(other) = installed_there(&unknown, all) {
            return Err(format!(
                "esa carpeta es de {}, que sigue instalada: sus archivos están en uso",
                other.name
            ));
        }
        Ok((unknown, false))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;
    use crate::testing::{CleanLog, FakeCleaning, FakeFinder};
    use purifex_domain::app_traces::{Candidate, TraceKind};

    const MINE: &str = r"C:\ProgramData\Fex Sonda";
    const THEIRS: &str = r"C:\ProgramData\Fex Sonda Vecina";

    fn app(name: &str) -> InstalledApp {
        InstalledApp {
            id: format!("HKCU:{name}"),
            name: name.into(),
            uninstall: Some("u.exe".into()),
            ..Default::default()
        }
    }

    fn cleaning(remembered: &[&str]) -> (Cleaning, Rc<RefCell<CleanLog>>) {
        let log = Rc::new(RefCell::new(CleanLog {
            remembered: remembered.iter().map(|n| app(n)).collect(),
            ..CleanLog::default()
        }));
        let found = [MINE, THEIRS]
            .map(|location| Candidate {
                kind: TraceKind::Folder,
                location: location.into(),
                bytes: 10,
                ..Default::default()
            })
            .to_vec();
        let cleaning = Cleaning::new(
            Box::new(FakeFinder(found)),
            Box::new(FakeCleaning(log.clone())),
            Box::new(FakeCleaning(log.clone())),
        );
        (cleaning, log)
    }

    #[test]
    fn an_app_is_chosen_by_its_whole_name_or_id_and_a_part_only_suggests() {
        let apps = vec![app("Discord"), app("Git"), app("Git LFS")];
        assert_eq!(find(&apps, " discord ").unwrap().name, "Discord");
        assert_eq!(find(&apps, "HKCU:Git LFS").unwrap().name, "Git LFS");
        assert_eq!(
            find(&apps, "Git").unwrap().name,
            "Git",
            "the exact name wins over a longer one"
        );
        let one = find(&apps, "cord").unwrap_err();
        assert!(one.contains("¿Querías decir «Discord»?"), "{one}");
        assert!(find(&apps, "gi").unwrap_err().contains("varias apps"));
        assert!(find(&apps, "nada").unwrap_err().contains("no hay ninguna"));
        assert!(find(&apps, " ").is_err());
    }

    #[test]
    fn a_neighbour_with_a_longer_name_is_never_uninstalled_or_forced_instead() {
        let neighbour = vec![app("Fex Sonda Vecina")];
        let (mut c, log) = cleaning(&[]);
        let err = c.uninstall(&neighbour, "Fex Sonda").unwrap_err();
        assert!(err.contains("¿Querías decir «Fex Sonda Vecina»?"), "{err}");
        let err = c.force_uninstall(&neighbour, "Fex Sonda").unwrap_err();
        assert!(err.contains("¿Querías decir"), "{err}");
        let log = log.borrow();
        assert!(log.launched.is_empty() && log.removed.is_empty());
    }

    #[test]
    fn an_uninstalled_app_is_searched_as_itself_while_its_neighbour_stays_installed() {
        let neighbour = vec![app("Fex Sonda Vecina")];
        let (mut c, _) = cleaning(&["Fex Sonda"]);
        let report = c
            .clean(&neighbour, &neighbour, "Fex Sonda", false, None)
            .unwrap();
        assert_eq!(report.app, "Fex Sonda");
        assert!(!report.still_installed);
        let places: Vec<&str> = report
            .proposed
            .iter()
            .map(|t| t.location.as_str())
            .collect();
        assert_eq!(places, [MINE], "nothing of the neighbour");
    }

    #[test]
    fn a_remembered_app_that_is_installed_but_not_listed_is_never_taken_for_gone() {
        let hidden = vec![app("Fex Sonda")];
        let (c, _) = cleaning(&["Fex Sonda"]);
        let err = c.resolve(&[], &hidden, "Fex Sonda").unwrap_err();
        assert!(err.contains("sigue instalada"), "{err}");
    }

    #[test]
    fn without_a_remembered_app_a_part_of_an_installed_name_is_refused() {
        let neighbour = vec![app("Fex Sonda Vecina")];
        let (c, _) = cleaning(&[]);
        let err = c.resolve(&neighbour, &neighbour, "Fex Sonda").unwrap_err();
        assert!(err.contains("(Fex Sonda Vecina)"), "{err}");
    }
}
