//! The command that really uninstalls, from the one an app registered. Many apps installed
//! with Windows Installer register `msiexec /I{code}`, which opens the maintenance window
//! (repair, change, remove). The list of apps of Windows removes them; so does Purifex.

/// `command` as it must be run to uninstall: `msiexec` asked to open the product `{code}` is
/// asked to remove it. Anything else is left as registered.
pub fn that_removes(command: &str) -> String {
    let trimmed = command.trim();
    if !runs_msiexec(trimmed) {
        return trimmed.to_string();
    }
    // ASCII letters keep their place in lower case, so the offsets hold for `trimmed`.
    let lower = trimmed.to_ascii_lowercase();
    let switch = lower.match_indices("/i").find(|(at, _)| {
        let after = lower[at + 2..].trim_start().trim_start_matches('"');
        after.starts_with('{')
    });
    match switch {
        Some((at, _)) => format!("{}/X{}", &trimmed[..at], &trimmed[at + 2..]),
        None => trimmed.to_string(),
    }
}

/// A command split into its program and what is given to it, as it is written.
#[derive(Debug, PartialEq, Eq)]
pub struct Parts<'a> {
    pub program: &'a str,
    pub arguments: &'a str,
}

/// Splits `command` the way Windows reads it, without a shell. A path with spaces and no
/// quotes ends at the first `.exe` that `is_file`, or at the first `.exe` of a whole path.
pub fn split(command: &str, is_file: impl Fn(&str) -> bool) -> Option<Parts<'_>> {
    let command = command.trim();
    if let Some(rest) = command.strip_prefix('"') {
        let (program, arguments) = rest.split_once('"')?;
        return parts(program, arguments);
    }
    let lower = command.to_ascii_lowercase();
    let ends: Vec<usize> = lower
        .match_indices(".exe")
        .map(|(at, found)| at + found.len())
        .filter(|end| matches!(lower[*end..].chars().next(), None | Some(' ' | '/')))
        .collect();
    let whole = |end: &usize| {
        let path = &command[..*end];
        !path.contains('"') && (path.get(1..3) == Some(":\\") || !path.contains(' '))
    };
    let end = ends
        .iter()
        .find(|end| is_file(&command[..**end]))
        .or_else(|| ends.iter().find(|end| whole(end)))
        .copied()
        .unwrap_or_else(|| command.find(' ').unwrap_or(command.len()));
    parts(&command[..end], &command[end..])
}

fn parts<'a>(program: &'a str, arguments: &'a str) -> Option<Parts<'a>> {
    (!program.trim().is_empty()).then_some(Parts {
        program,
        arguments: arguments.trim_start(),
    })
}

/// Whether the uninstaller of the app of this id must start without the permission Purifex
/// has: an app of one person is written down where any program of theirs can write.
pub fn runs_as_the_person(app_id: &str, elevated: bool) -> bool {
    elevated && app_id.starts_with("HKCU:")
}

/// Whether the program of the command is `msiexec`, with or without its path and extension.
fn runs_msiexec(command: &str) -> bool {
    let program = match command.strip_prefix('"') {
        Some(rest) => rest.split('"').next().unwrap_or_default(),
        None => command.split([' ', '/']).next().unwrap_or_default(),
    };
    let name = program.rsplit('\\').next().unwrap_or_default();
    name.eq_ignore_ascii_case("msiexec") || name.eq_ignore_ascii_case("msiexec.exe")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_installer_asked_to_open_a_product_is_asked_to_remove_it() {
        for (registered, run) in [
            (
                "MsiExec.exe /I{B6677AC4-0000-0000-0000-000000000000}",
                "MsiExec.exe /X{B6677AC4-0000-0000-0000-000000000000}",
            ),
            ("msiexec /i {AB} /qb", "msiexec /X {AB} /qb"),
            (
                r#""C:\Windows\System32\msiexec.exe" /i"{AB}""#,
                r#""C:\Windows\System32\msiexec.exe" /X"{AB}""#,
            ),
            ("msiexec.exe/I{AB}", "msiexec.exe/X{AB}"),
        ] {
            assert_eq!(that_removes(registered), run);
        }
    }

    #[test]
    fn a_command_is_split_into_its_program_and_the_rest_untouched() {
        let bun = r#"powershell -c "& 'C:\u\uninstall.ps1' -PauseOnError" -ExecutionPolicy Bypass"#;
        for (command, program, arguments) in [
            (r#""C:\X Y\u.exe" /S"#, r"C:\X Y\u.exe", "/S"),
            (
                r"C:\Program Files\X\u.exe /S",
                r"C:\Program Files\X\u.exe",
                "/S",
            ),
            ("MsiExec.exe/X{AB}", "MsiExec.exe", "/X{AB}"),
            (r"msiexec /x C:\y.exe /q", "msiexec", r"/x C:\y.exe /q"),
            (bun, "powershell", &bun[11..]),
            ("calc & del x", "calc", "& del x"),
        ] {
            let found = split(command, |_| false);
            assert_eq!(found, Some(Parts { program, arguments }), "{command}");
        }
        assert_eq!(split("  ", |_| false), None);
        // The program that is there wins over a shorter path that only looks like one.
        let odd = r"C:\a.exe files\u.exe /S";
        let found = split(odd, |p| p == r"C:\a.exe files\u.exe").unwrap();
        assert_eq!(found.arguments, "/S");
    }

    #[test]
    fn only_an_app_of_one_person_started_from_an_administrator_loses_the_permission() {
        assert!(runs_as_the_person("HKCU:X", true));
        assert!(!runs_as_the_person("HKCU:X", false));
        assert!(!runs_as_the_person("HKLM64:X", true));
    }

    #[test]
    fn what_already_removes_or_is_not_a_product_code_stays_as_registered() {
        for command in [
            "MsiExec.exe /X{AB}",
            r"msiexec /i C:\x\setup.msi",
            r#""C:\X\unins000.exe" /I{AB}"#,
            r"C:\tools\notmsiexec.exe /I{AB}",
        ] {
            assert_eq!(that_removes(command), command);
        }
    }
}
