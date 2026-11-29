//! Purifex: the program. It creates the real adapters, hands them to the
//! application and prints what it returns. The decisions are not here.
//! See `ARCHITECTURE.md`.

#[cfg(windows)]
mod shell;

/// Writes a line to the standard output. A closed pipe (`| head`) is not an error.
#[cfg(windows)]
fn say(line: &str) {
    use std::io::Write;
    let _ = writeln!(std::io::stdout(), "{line}");
}

#[cfg(windows)]
fn main() {
    use purifex_app::Command;

    purifex_platform::install_stderr_log();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let command = match Command::parse(&args) {
        Ok(command) => command,
        Err(error) => {
            purifex_domain::log_error!("{error}");
            std::process::exit(2);
        }
    };
    let mut app = build_app();
    match command {
        Command::Mcp => serve_mcp(&mut app),
        Command::Ui(options) => open_window(app, options),
        other => run_command(other, &mut app),
    }
}

/// The install monitor over the real pictures, installer, dialog and logs.
#[cfg(windows)]
fn install_monitor() -> purifex_app::Monitoring {
    use purifex_platform::{LocalInstallLogs, ShellInstaller, WindowsFilePicker, WindowsPicture};
    purifex_app::Monitoring::new(
        Box::new(WindowsPicture),
        Box::new(ShellInstaller),
        Box::new(WindowsFilePicker),
        Box::new(LocalInstallLogs::new()),
    )
}

/// The application with the real adapters of Windows: the only place that knows them.
#[cfg(windows)]
fn build_app() -> impl purifex_app::Services + 'static {
    use purifex_app::{AllApps, App, Archive, Candidates, Fixer, Offering, Recorder, Scanner};
    use purifex_platform::{
        BrowserOpener, ExplorerOpener, JsonlCandidates, JsonlHistory, LocalAppList,
        LocalSessionArchive, LocalSessionFile, RegeditViewer, RegistryApps, SetupApiInventory,
        StorePackages, SystemClock, SystemFixes, WindowsElevation, WindowsPicker, WindowsSampler,
        WindowsUpdateOffers,
    };

    let scanner = Scanner::new(SetupApiInventory, SystemClock::new());
    // The game's program, as it appears in the process list.
    let sampler = WindowsSampler::new(&["League of Legends.exe"]);
    let recorder = Recorder::new(sampler, SystemClock::new(), LocalSessionFile::default());
    let archive = Archive::new(LocalSessionArchive::new());
    let fixer = Fixer::new(Box::new(SystemFixes::new()), Box::new(JsonlHistory::new()));
    let offering = Offering::new(std::sync::Arc::new(WindowsUpdateOffers));
    App::new(scanner, recorder, archive)
        .with_fixer(fixer)
        .with_offers(offering)
        .with_candidates(Candidates::new(Box::new(JsonlCandidates::new())))
        .with_opener(Box::new(BrowserOpener))
        .with_folder_opener(Box::new(ExplorerOpener))
        .with_app_list_store(Box::new(LocalAppList::new()))
        .with_registry_viewer(Box::new(RegeditViewer))
        .with_window_picker(Box::new(WindowsPicker))
        .with_apps(Box::new(AllApps::new(vec![
            Box::new(RegistryApps),
            Box::new(StorePackages),
        ])))
        .with_cleaning(cleaning())
        .with_monitoring(install_monitor())
        .with_startup(Box::new(purifex_platform::WindowsStartup))
        .with_elevation(Box::new(WindowsElevation))
        .with_disk(disk_scans())
}

/// The cleaning of what apps leave and of the junk, over the real adapters.
#[cfg(windows)]
fn cleaning() -> purifex_app::Cleaning {
    use purifex_app::{Cleaning, UninstallByKind};
    use purifex_platform::{
        LocalBackups, LocalCleanup, LocalInstallLogs, RegisteredUninstaller, StoreUninstaller,
        SystemClock, WindowsProcesses, WindowsRestorePoints, WindowsSeedProbe, WindowsTraceFinder,
    };

    Cleaning::new(
        Box::new(WindowsTraceFinder),
        Box::new(UninstallByKind::new(
            Box::new(RegisteredUninstaller),
            Box::new(StoreUninstaller),
        )),
        Box::new(LocalCleanup::new()),
    )
    .with_probe(Box::new(WindowsSeedProbe))
    .with_restore_points(Box::new(WindowsRestorePoints))
    .with_backups(Box::new(LocalBackups::new()))
    .with_processes(Box::new(WindowsProcesses))
    .with_clock(Box::new(SystemClock::new()))
    .with_logs(Box::new(LocalInstallLogs::new()))
    .with_junk(Box::new(purifex_platform::WindowsJunk))
}

/// The scan of the disks over the real walker.
#[cfg(windows)]
fn disk_scans() -> purifex_app::DiskScans {
    purifex_app::DiskScans::new(
        std::sync::Arc::new(purifex_platform::WindowsDiskWalker),
        std::sync::Arc::new(purifex_platform::WindowsVolumes),
    )
    .with_store(std::sync::Arc::new(
        purifex_platform::LocalDiskSnapshots::new(),
    ))
}

/// The MCP server: it talks over the standard input and output until the client leaves.
#[cfg(windows)]
fn serve_mcp(app: &mut dyn purifex_app::Services) {
    let stdin = std::io::stdin();
    if let Err(error) = purifex_app::mcp::serve(app, stdin.lock(), std::io::stdout()) {
        purifex_domain::log_error!("mcp: {error}");
        std::process::exit(1);
    }
}

/// The window (or the screenshot of it).
#[cfg(windows)]
fn open_window(app: impl purifex_app::Services + 'static, options: purifex_app::UiOptions) {
    if options.screenshot.is_none() {
        purifex_platform::close_own_console();
    }
    if let Err(error) = shell::run(Box::new(app), options) {
        purifex_domain::log_error!("{error}");
        std::process::exit(1);
    }
}

/// Any other order: run it, print what it says, and exit with its status.
#[cfg(windows)]
fn run_command(command: purifex_app::Command, app: &mut dyn purifex_app::Services) {
    let output = command.run(app, &mut |line| say(line));
    say(&output.text);
    std::process::exit(if output.ok { 0 } else { 1 });
}

/// Purifex only has its system adapters for Windows so far.
#[cfg(not(windows))]
fn main() {
    purifex_domain::log_error!("Purifex does not have an adapter for this system yet.");
    std::process::exit(1);
}
