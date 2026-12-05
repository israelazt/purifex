//! Starts the uninstaller that an app registered, the way the Windows list of apps
//! does. It does not wait: the uninstaller shows its own window and the user
//! finishes it there.

use std::io::ErrorKind;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command};
use std::sync::Arc;

use purifex_domain::apps::InstalledApp;
use purifex_domain::ports::{Elevation, Running, Uninstaller};
use purifex_domain::uninstall_command::{runs_as_the_person, split, that_removes};
use purifex_domain::windows_tools::{must_not_be_searched, WindowsTool};

use super::as_the_person;
use super::process_tree::ProcessTree;
use crate::elevation::WindowsElevation;
use crate::system_tools;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct RegisteredUninstaller;

/// The command as the app registered it.
fn registered(app: &InstalledApp) -> Result<&str, String> {
    let command = app
        .uninstall
        .as_deref()
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .ok_or("esta app no registró cómo desinstalarla")?;
    if command.contains(['\n', '\r']) {
        return Err("el comando de desinstalación tiene varias líneas: no se ejecuta".into());
    }
    Ok(command)
}

/// How an uninstaller is started: a program and its arguments, exactly as written. No shell
/// reads them, so nothing in them chains another command.
#[derive(Debug, PartialEq, Eq)]
struct Start {
    program: String,
    arguments: String,
    /// Whether the program is the shell of Windows, run for a script.
    shell: bool,
}

/// What only a shell can run, with the command it is given. The registry is writable by
/// programs, so there anything that chains commands is refused.
fn through_shell(command: &str) -> Result<Start, String> {
    if command.contains(['&', '|', '<', '>', '^', '%']) {
        return Err(
            "el comando de desinstalación tiene caracteres que no se ejecutan desde aquí".into(),
        );
    }
    Ok(Start {
        program: whole(WindowsTool::Cmd),
        arguments: format!("/C \"{command}\""),
        shell: true,
    })
}

fn is_batch(program: &str) -> bool {
    let lower = program.to_ascii_lowercase();
    lower.ends_with(".bat") || lower.ends_with(".cmd")
}

fn whole(tool: WindowsTool) -> String {
    system_tools::path_of(tool).to_string_lossy().into_owned()
}

/// `elevated` says whether Purifex runs with permission: then a program that would have to
/// be searched for is not started.
fn how_to_start(app: &InstalledApp, elevated: bool) -> Result<Start, String> {
    let command = that_removes(registered(app)?);
    let parts = split(&command, |path| Path::new(path).is_file())
        .ok_or("el comando de desinstalación no nombra ningún programa")?;
    if parts.program.contains('%') {
        return Err("el desinstalador se nombra con una variable: no se ejecuta desde aquí".into());
    }
    let program = match WindowsTool::named(parts.program) {
        Some(tool) => whole(tool),
        None => parts.program.to_string(),
    };
    if must_not_be_searched(&app.id, &program, elevated) {
        return Err(format!(
            "el desinstalador se nombra sin su ruta ({program}): con permisos de administrador Purifex no lo busca ni lo ejecuta. Para esta, abre Purifex sin permisos de administrador, o quítala desde Configuración > Aplicaciones."
        ));
    }
    if is_batch(&program) {
        return through_shell(&command);
    }
    Ok(Start {
        program,
        arguments: parts.arguments.to_string(),
        shell: false,
    })
}

/// Programs of Windows that take what to remove as arguments: a well formed command is enough.
const OF_WINDOWS: [&str; 2] = ["msiexec", "rundll32"];

/// The program, when it is given with its whole path and is not there, or is empty. What
/// cannot be told (a bare name that Windows looks for, a file that cannot be looked at) is
/// `None`: Windows decides.
fn missing_program(program: &str) -> Option<&str> {
    let path = Path::new(program);
    let of_windows = path.file_stem().is_some_and(|stem| {
        OF_WINDOWS
            .iter()
            .any(|name| stem.eq_ignore_ascii_case(name))
    });
    if of_windows || !path.is_absolute() {
        return None;
    }
    let gone = match std::fs::metadata(path) {
        Ok(found) => !found.is_file() || found.len() == 0,
        Err(error) => error.kind() == ErrorKind::NotFound,
    };
    gone.then_some(program)
}

/// With the rights Purifex has.
fn spawn(start: &Start) -> std::io::Result<Child> {
    let mut command = Command::new(&start.program);
    command.raw_arg(&start.arguments);
    // Only the shell is hidden: an uninstaller that talks in a console shows it.
    if start.shell {
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command.spawn()
}

fn run(app: &InstalledApp, start: &Start) -> Result<ProcessTree, String> {
    if runs_as_the_person(&app.id, WindowsElevation.is_elevated()) {
        let line = format!("\"{}\" {}", start.program, start.arguments);
        return as_the_person::start(&line).map(ProcessTree::of_process);
    }
    let started = match spawn(start) {
        // A name that is not a program by itself (a script of the `PATH`): the shell finds it.
        Err(e) if e.kind() == ErrorKind::NotFound && !Path::new(&start.program).is_absolute() => {
            spawn(&through_shell(&that_removes(registered(app)?))?)
        }
        other => other,
    };
    started
        .map(ProcessTree::of)
        .map_err(|e| format!("no se pudo iniciar el desinstalador: {e}"))
}

impl Uninstaller for RegisteredUninstaller {
    fn check(&self, app: &InstalledApp) -> Result<(), String> {
        match missing_program(&how_to_start(app, WindowsElevation.is_elevated())?.program) {
            None => Ok(()),
            Some(program) => Err(format!(
                "El desinstalador de {} no está en su sitio ({program}). Puedes quitarla con la desinstalación forzada.",
                app.name
            )),
        }
    }

    fn launch(&self, app: &InstalledApp) -> Result<Arc<dyn Running>, String> {
        let tree = run(app, &how_to_start(app, WindowsElevation.is_elevated())?)?;
        Ok(Arc::new(tree) as Arc<dyn Running>)
    }
}

#[cfg(test)]
mod tests {

    use super::*;

    fn app(uninstall: Option<&str>) -> InstalledApp {
        InstalledApp {
            id: "HKLM64:x".into(),
            name: "X".into(),
            uninstall: uninstall.map(String::from),
            ..Default::default()
        }
    }

    #[test]
    fn an_uninstaller_that_is_gone_or_empty_is_said_with_its_path() {
        let dir = std::env::temp_dir().join(format!("purifex-launcher-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (empty, full) = (dir.join("empty.exe"), dir.join("full.exe"));
        std::fs::write(&empty, b"").unwrap();
        std::fs::write(&full, b"MZ").unwrap();
        let quoted = |path: &Path| format!("\"{}\" /S", path.display());
        let check = |command: String| RegisteredUninstaller.check(&app(Some(&command)));
        assert!(check(quoted(&full)).is_ok());
        for gone in [&empty, &dir.join("gone.exe")] {
            let error = check(quoted(gone)).unwrap_err();
            assert!(error.contains(&gone.display().to_string()), "{error}");
            assert!(error.contains("desinstalación forzada"), "{error}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_windows_finds_by_itself_is_not_second_guessed() {
        for command in [
            "MsiExec.exe /X{0A1B2C3D-0000-0000-0000-000000000000}",
            r"C:\Windows\System32\rundll32.exe C:\X\y.dll,Remove",
            r"C:\no\such\folder\msiexec.exe /x",
            "uninstall.exe /S",
            "winget uninstall x",
        ] {
            let start = how_to_start(&app(Some(command)), false).unwrap();
            assert_eq!(missing_program(&start.program), None, "{command}");
        }
    }

    #[test]
    fn with_permission_a_known_tool_goes_by_its_whole_path_and_the_rest_are_told_what_to_do() {
        let library = app(Some(r#"regsvr32 /u /s "C:\X\a.dll""#));
        let start = how_to_start(&library, true).unwrap();
        assert_eq!(start.program, whole(WindowsTool::Regsvr32));
        let winget = app(Some("winget uninstall x"));
        let Err(why) = how_to_start(&winget, true) else {
            panic!("winget is not refused");
        };
        assert!(why.contains("sin su ruta"), "{why}");
        assert!(why.contains("sin permisos de administrador"), "{why}");
        assert!(why.contains("Configuración > Aplicaciones"), "{why}");
    }

    #[test]
    fn signs_of_a_shell_are_text_for_a_program_and_refused_for_a_script() {
        let bun = r#"powershell -c "& 'C:\u\uninstall.ps1'" -ExecutionPolicy Bypass"#;
        let start = how_to_start(&app(Some(bun)), false).unwrap();
        assert_eq!(start.program, whole(WindowsTool::Powershell));
        assert!(start.arguments.starts_with(r#"-c "& "#));
        let script = how_to_start(&app(Some(r#""C:\X\u.cmd" /S"#)), false).unwrap();
        assert_eq!(script.program, whole(WindowsTool::Cmd));
        assert!(script.shell);
        for bad in [
            r#""C:\X\u.cmd" & calc"#,
            r"%COMSPEC% /c x",
            "a\nb",
            "",
            "   ",
        ] {
            assert!(how_to_start(&app(Some(bad)), false).is_err(), "{bad:?}");
        }
        assert!(how_to_start(&app(None), false).is_err());
    }

    #[test]
    fn a_product_removed_by_msiexec_alone_is_started_from_system32() {
        let command = "MsiExec.exe /X{0A1B2C3D-0000-0000-0000-000000000000}";
        for elevated in [false, true] {
            let start = how_to_start(&app(Some(command)), elevated).unwrap();
            assert!(
                start.program.ends_with(r"\System32\msiexec.exe"),
                "{}",
                start.program
            );
            assert!(Path::new(&start.program).is_file());
        }
    }

    #[test]
    fn with_permission_a_program_without_its_path_is_not_started_and_it_is_said() {
        for command in ["uninstall.exe /S", "winget uninstall x", "u.cmd /S"] {
            let mut of_the_machine = app(Some(command));
            of_the_machine.id = "HKLM64:x".into();
            let error = how_to_start(&of_the_machine, true).unwrap_err();
            assert!(error.contains("sin su ruta"), "{error}");
            assert!(how_to_start(&of_the_machine, false).is_ok(), "{command}");
            // An app of one person starts without the permission.
            let mut of_one_person = app(Some(command));
            of_one_person.id = "HKCU:x".into();
            assert!(how_to_start(&of_one_person, true).is_ok(), "{command}");
        }
    }

    #[test]
    fn what_follows_an_ampersand_never_runs_as_another_command() {
        let marker = std::env::temp_dir().join(format!("purifex-chain-{}.txt", std::process::id()));
        let _ = std::fs::remove_file(&marker);
        // The test program itself, asked to run no test.
        let me = std::env::current_exe().unwrap();
        let command = format!(
            "\"{}\" --exact nothing_by_this_name & echo chained > \"{}\"",
            me.display(),
            marker.display()
        );
        let tree = RegisteredUninstaller.launch(&app(Some(&command))).unwrap();
        let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while !tree.finished() && std::time::Instant::now() < end {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert!(tree.finished());
        assert!(!marker.exists());
    }
}
