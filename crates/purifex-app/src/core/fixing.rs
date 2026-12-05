//! A fix that needs an administrator, confirmed in a window that is not one: Windows is
//! asked for the permission and the program, started again with it, goes on by itself.

use purifex_domain::fix::spec;
use purifex_domain::ports::Resume;
use purifex_domain::view::{Action, Confirm, Page};

use super::Core;

const WITHOUT_PERMISSION: &str =
    "Sin permiso de administrador no se puede hacer este cambio. No se ha cambiado nada.";

impl Core {
    /// How the program would go on, when what was confirmed needs a permission it lacks.
    pub(super) fn fix_needing_permission(&self, confirm: &Confirm) -> Option<Resume> {
        let (fix, resume) = match confirm {
            Confirm::Apply(id) => (id.clone(), Resume::ApplyFix(id.clone())),
            Confirm::Undo(seq) => {
                let entry = self.model.history.iter().flatten().find(|e| e.seq == *seq);
                (entry?.fix.clone(), Resume::UndoFix(*seq))
            }
            _ => return None,
        };
        let needs = spec(&fix).is_some_and(|s| s.needs_admin);
        (needs && !self.services.is_elevated()).then_some(resume)
    }

    pub(super) fn restart_for_fix(&mut self, resume: &Resume) {
        match self.services.restart_elevated(resume) {
            Ok(()) => self.quit = true,
            Err(why) => {
                purifex_domain::log_error!("fix as administrator: {why}");
                self.model.error = Some(WITHOUT_PERMISSION.into());
            }
        }
    }

    /// How the program, started again as an administrator, goes on applying a fix.
    pub fn resume_apply_fix(&mut self, id: String) {
        self.resume_on(Page::Fixes, Action::AskFix(id));
    }

    pub fn resume_undo_fix(&mut self, seq: u64) {
        self.resume_on(Page::Fixes, Action::AskUndo(seq));
    }
}
