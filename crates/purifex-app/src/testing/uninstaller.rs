//! The uninstaller of the cleaning fakes, and what it hands back.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use purifex_domain::apps::InstalledApp;
use purifex_domain::ports::{Running, Uninstaller};

use super::FakeCleaning;

/// An uninstaller that ends when the test says so.
#[derive(Debug, Default)]
pub struct FakeRunning(pub Arc<AtomicBool>);

impl Running for FakeRunning {
    fn finished(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

impl Uninstaller for FakeCleaning {
    fn check(&self, app: &InstalledApp) -> Result<(), String> {
        if self.0.borrow().no_uninstaller.contains(&app.name) {
            return Err(format!(
                "El desinstalador de {} no está en su sitio.",
                app.name
            ));
        }
        Ok(())
    }

    fn launch(&self, app: &InstalledApp) -> Result<Arc<dyn Running>, String> {
        let mut log = self.0.borrow_mut();
        log.launched.push(app.name.clone());
        Ok(Arc::new(FakeRunning(log.uninstaller_ended.clone())))
    }
}
