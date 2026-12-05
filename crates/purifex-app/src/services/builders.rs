//! How the services are put together: `new` and the `with_*` that give each optional part.

use purifex_domain::apps::InstalledApp;

use super::*;

/// The services of the application over real (or fake) ports.
pub struct App<I, C, S, C2, F, A> {
    pub(super) scanner: Scanner<I, C>,
    pub(super) recorder: Recorder<S, C2, F>,
    pub(super) archive: Archive<A>,
    pub(super) fixer: Fixer,
    pub(super) offering: Offering,
    pub(super) device_read: crate::device_read::DeviceRead,
    pub(super) disk: DiskScans,
    pub(super) trace_search: TraceSearch,
    pub(super) restore_run: crate::restore_run::RestoreRun,
    pub(super) uninstall_prep: crate::uninstall_prep::UninstallPrep,
    pub(super) candidates: Candidates,
    pub(super) opener: Option<Box<dyn UrlOpener>>,
    pub(super) folder_opener: Option<Box<dyn purifex_domain::ports::FolderOpener>>,
    pub(super) registry_viewer: Option<Box<dyn purifex_domain::ports::RegistryViewer>>,
    pub(super) app_list_store: Option<Box<dyn purifex_domain::ports::AppListStore>>,
    pub(super) window_picker: Option<Box<dyn purifex_domain::ports::WindowPicker>>,
    pub(super) inventory: Option<Box<dyn AppInventory>>,
    pub(super) cleaning: Cleaning,
    pub(super) monitoring: crate::monitoring::Monitoring,
    pub(super) startup: Option<Box<dyn purifex_domain::ports::StartupSource>>,
    pub(super) elevation: Option<Box<dyn Elevation>>,
}

impl<I, C, S, C2, F, A> App<I, C, S, C2, F, A> {
    pub fn new(scanner: Scanner<I, C>, recorder: Recorder<S, C2, F>, archive: Archive<A>) -> Self {
        Self {
            scanner,
            recorder,
            archive,
            fixer: Fixer::disabled(),
            offering: Offering::default(),
            device_read: Default::default(),
            disk: Default::default(),
            trace_search: Default::default(),
            restore_run: Default::default(),
            uninstall_prep: Default::default(),
            candidates: Candidates::default(),
            opener: None,
            folder_opener: None,
            registry_viewer: None,
            app_list_store: None,
            window_picker: None,
            inventory: None,
            cleaning: Cleaning::default(),
            monitoring: crate::monitoring::Monitoring::default(),
            startup: None,
            elevation: None,
        }
    }

    /// What uninstalls apps and cleans what they leave (none until given).
    pub fn with_cleaning(mut self, cleaning: Cleaning) -> Self {
        self.cleaning = cleaning;
        self
    }

    /// What starts with Windows (none until given).
    pub fn with_startup(mut self, startup: Box<dyn purifex_domain::ports::StartupSource>) -> Self {
        self.startup = Some(startup);
        self
    }

    /// The install monitor: pictures, installer, dialog and logs (none until given).
    pub fn with_monitoring(mut self, monitoring: crate::monitoring::Monitoring) -> Self {
        self.monitoring = monitoring;
        self
    }

    /// What tells whether the program is an administrator and restarts it as one (none
    /// until given: it then says it is not, and cannot restart).
    pub fn with_elevation(mut self, elevation: Box<dyn Elevation>) -> Self {
        self.elevation = Some(elevation);
        self
    }

    /// Where the installed apps are read (none until given).
    pub fn with_apps(mut self, inventory: Box<dyn AppInventory>) -> Self {
        self.inventory = Some(inventory);
        self
    }

    /// What opens a web page (none until given).
    /// How a folder is opened in the file explorer (nothing until given).
    pub fn with_folder_opener(
        mut self,
        opener: Box<dyn purifex_domain::ports::FolderOpener>,
    ) -> Self {
        self.folder_opener = Some(opener);
        self
    }

    /// How a key of the registry is shown in the registry editor (nothing until given).
    pub fn with_registry_viewer(
        mut self,
        viewer: Box<dyn purifex_domain::ports::RegistryViewer>,
    ) -> Self {
        self.registry_viewer = Some(viewer);
        self
    }

    /// What tells which program owns the window under the pointer (hunter mode).
    pub fn with_window_picker(
        mut self,
        picker: Box<dyn purifex_domain::ports::WindowPicker>,
    ) -> Self {
        self.window_picker = Some(picker);
        self
    }

    /// Where the choices for the list of apps are kept (not kept until given).
    pub fn with_app_list_store(
        mut self,
        store: Box<dyn purifex_domain::ports::AppListStore>,
    ) -> Self {
        self.app_list_store = Some(store);
        self
    }

    pub fn with_opener(mut self, opener: Box<dyn UrlOpener>) -> Self {
        self.opener = Some(opener);
        self
    }

    /// Where the proposals for drivers are kept (none until given).
    pub fn with_candidates(mut self, candidates: Candidates) -> Self {
        self.candidates = candidates;
        self
    }

    /// How the devices are read off the thread of the window, for the page of fixes
    /// (read where they are asked for until given).
    pub fn with_device_read(mut self, read: crate::device_read::DeviceRead) -> Self {
        self.device_read = read;
        self
    }

    /// Where driver offers are searched (none until given).
    pub fn with_offers(mut self, offering: Offering) -> Self {
        self.offering = offering;
        self
    }

    /// How the disk is scanned (not at all until given).
    pub fn with_disk(mut self, disk: crate::disk_scan::DiskScans) -> Self {
        self.disk = disk;
        self
    }

    pub(super) fn registered(&self, id: &str) -> Result<bool, String> {
        self.inventory
            .as_ref()
            .ok_or("esta versión no sabe leer las apps instaladas")?
            .still_registered(id)
    }

    /// The apps installed: the ones to show, and everything installed.
    pub(super) fn installed(&self) -> Result<(Vec<InstalledApp>, Vec<InstalledApp>), String> {
        let all = self
            .inventory
            .as_ref()
            .ok_or("esta versión no sabe leer las apps instaladas")?
            .apps()?;
        Ok((listed(all.clone()), all))
    }

    /// The fixes this application can make (none until given).
    pub fn with_fixer(mut self, fixer: Fixer) -> Self {
        self.fixer = fixer;
        self
    }
}
