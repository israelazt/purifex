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
