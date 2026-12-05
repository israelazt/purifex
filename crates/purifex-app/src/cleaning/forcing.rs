//! A forced uninstall: for an app whose own uninstaller fails or is gone. Its uninstaller is not
//! started. What Windows knows of it (its entry in `Uninstall`) goes to the quarantine, after the
//! same safety net as a normal uninstall (a restore point, a copy of its registration); with the
//! entry gone the app counts as removed, and what it left is looked for and shown like any other.

use purifex_domain::app_traces::{Evidence, Trace, TraceKind};
use purifex_domain::apps::InstalledApp;
use purifex_domain::cleanup_log::CleanupState;
use purifex_domain::safeguard::Started;

use super::{find, Cleaning, UninstallJob};

/// Why the entry of a forced app is taken out; it also tells afterwards that it was forced.
const FORCED_ENTRY: &str = "la entrada con la que la app se registró en Windows";

impl Cleaning {
    /// Whether the app was removed by force: its entry is in the quarantine for that.
    pub(super) fn was_forced(&self, app: &InstalledApp) -> bool {
        let (Some(store), Some(key)) = (&self.store, app.registry_key()) else {
            return false;
        };
        store.entries().is_ok_and(|entries| {
            entries.iter().any(|e| {
                e.state == CleanupState::Removed
                    && e.trace.location == key
                    && e.trace.why == FORCED_ENTRY
            })
        })
    }

    /// The quick part of a forced removal: which app and whether it can be forced. Protected
    /// apps are refused, and so is one that has no entry of its own to take out (an app of the
    /// Store). The slow part and the removal are those of `UninstallJob` and `finish_uninstall`.
    pub fn prepare_force(
        &self,
        apps: &[InstalledApp],
        query: &str,
    ) -> Result<UninstallJob, String> {
        let app = find(apps, query)?.clone();
        if let Some(why) = app.protection() {
            return Err(format!("{} no se quita desde aquí: {why}", app.name));
        }
        if app.registry_key().is_none() {
            return Err(format!(
                "{} no tiene entrada propia en el registro: usa su desinstalador",
                app.name
            ));
        }
        Ok(self.job(app, true))
    }

    /// Forces the removal of an installed app, all at once.
    pub fn force_uninstall(
        &mut self,
        apps: &[InstalledApp],
        query: &str,
    ) -> Result<Started, String> {
        let job = self.prepare_force(apps, query)?;
        let prepared = job.run(&|_| {});
        self.finish_uninstall(prepared)
    }

    /// Takes the entry of the app out of `Uninstall`, into the quarantine.
    pub(super) fn remove_entry(&mut self, app: &InstalledApp) -> Result<(), String> {
        let location = app
            .registry_key()
            .ok_or("esta app no tiene entrada propia")?;
        let entry = Trace {
            kind: TraceKind::RegistryKey,
            location,
            why: FORCED_ENTRY.into(),
            evidence: Evidence::RegisteredInstall,
            ..Default::default()
        };
        let done = self.remove_all(&app.name, std::slice::from_ref(&entry))?;
        match done.failed.into_iter().next() {
            Some((_, why)) => Err(format!("no se pudo quitar su entrada del registro: {why}")),
            None => Ok(()),
        }
    }
}
