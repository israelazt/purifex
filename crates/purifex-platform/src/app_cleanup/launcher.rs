//! Starts the uninstaller that an app registered, the way the Windows list of apps
//! does. It does not wait: the uninstaller shows its own window and the user
//! finishes it there.

use std::io::ErrorKind;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use purifex_domain::apps::InstalledApp;
use purifex_domain::ports::{Running, Uninstaller};
use purifex_domain::seeds::command_path;
use purifex_domain::uninstall_command::that_removes;

use super::process_tree::ProcessTree;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct RegisteredUninstaller;

/// The command as the app registered it, if it is safe to hand to the shell: the
/// registry is writable by programs, so anything that chains commands is refused.
pub fn safe_command(app: &InstalledApp) -> Result<&str, String> {
    let command = app
        .uninstall
        .as_deref()
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .ok_or("esta app no registró cómo desinstalarla")?;
    if command
        .chars()
        .any(|c| matches!(c, '&' | '|' | '<' | '>' | '^' | '%' | '\n' | '\r'))
    {
        return Err(
            "el comando de desinstalación tiene caracteres que no se ejecutan desde aquí".into(),
        );
    }
    Ok(command)
}

/// Programs of Windows that take what to remove as arguments: a well formed command is enough.
const OF_WINDOWS: [&str; 2] = ["msiexec", "rundll32"];

/// The program of `command` when it is given with its whole path and is not there, or is
/// empty. What cannot be told (a bare name that Windows looks for, a file that cannot be
/// looked at) is `None`: Windows decides.
fn missing_program(command: &str) -> Option<String> {
    let program = command_path(command)?;
    let path = Path::new(&program);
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

impl Uninstaller for RegisteredUninstaller {
    fn check(&self, app: &InstalledApp) -> Result<(), String> {
        match missing_program(safe_command(app)?) {
            None => Ok(()),
            Some(program) => Err(format!(
                "El desinstalador de {} no está en su sitio ({program}). Puedes quitarla con la desinstalación forzada.",
                app.name
            )),
        }
    }

    fn launch(&self, app: &InstalledApp) -> Result<Arc<dyn Running>, String> {
        let command = that_removes(safe_command(app)?);
        Command::new("cmd")
            .raw_arg(format!("/C \"{command}\""))
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map(|child| Arc::new(ProcessTree::of(child)) as Arc<dyn Running>)
            .map_err(|e| format!("no se pudo iniciar el desinstalador: {e}"))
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
            assert_eq!(missing_program(command), None, "{command}");
        }
    }

    #[test]
    fn the_usual_commands_pass_and_chained_or_empty_ones_do_not() {
        for ok in [
            r#""C:\Program Files\X\unins000.exe""#,
            "MsiExec.exe /X{0A1B2C3D-0000-0000-0000-000000000000}",
            r#""C:\X\u.exe" /uninstall"#,
        ] {
            assert!(safe_command(&app(Some(ok))).is_ok(), "{ok}");
        }
        for bad in [
            "calc & del /q C:\\x",
            "a | b",
            "a > b",
            "%COMSPEC% /c x",
            "x ^& y",
            "",
            "   ",
        ] {
            assert!(safe_command(&app(Some(bad))).is_err(), "{bad:?}");
        }
        assert!(safe_command(&app(None)).is_err());
    }
}
