//! The `PATH` of Windows: one value with many folders separated by `;`. An app adds its own
//! and often leaves it behind. Only that folder is taken out of the list, never the value.

/// The name of the value in the keys of the environment.
pub const VALUE: &str = "Path";
/// The environment of the person.
pub const OF_THE_USER: &str = r"HKCU\Environment";
/// The environment of every person of the computer.
pub const OF_THE_MACHINE: &str =
    r"HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Environment";

/// Whether the key is one of the two that hold the `PATH` of Windows.
pub fn is_environment(key: &str) -> bool {
    [OF_THE_USER, OF_THE_MACHINE]
        .iter()
        .any(|known| key.eq_ignore_ascii_case(known))
}

/// The folders of the list, as written, without the empty ones.
pub fn folders(list: &str) -> impl Iterator<Item = &str> {
    list.split(';').filter(|f| !f.trim().is_empty())
}

/// The list without `folder`; `None` when it is not in it. The rest stays exactly as written.
pub fn without(list: &str, folder: &str) -> Option<String> {
    let kept: Vec<&str> = list.split(';').filter(|f| !same(f, folder)).collect();
    (kept.len() < list.split(';').count()).then(|| kept.join(";"))
}

/// The list with `folder` at the end; `None` when it is already in it.
pub fn with(list: &str, folder: &str) -> Option<String> {
    if folders(list).any(|f| same(f, folder)) {
        return None;
    }
    let head = list.trim_end_matches(';');
    Some(match head.is_empty() {
        true => folder.to_string(),
        false => format!("{head};{folder}"),
    })
}

/// Two ways of writing the same folder: quotes, case and a last `\` do not count.
fn same(a: &str, b: &str) -> bool {
    let plain = |f: &str| {
        f.trim()
            .trim_matches('"')
            .trim_end_matches('\\')
            .to_lowercase()
    };
    plain(a) == plain(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = r"C:\A;;%USERPROFILE%\.bun\bin\;C:\B";

    #[test]
    fn taking_a_folder_out_leaves_the_rest_exactly_as_written() {
        let out = without(LIST, r"%userprofile%\.bun\bin").unwrap();
        assert_eq!(out, r"C:\A;;C:\B");
        assert_eq!(without(LIST, r"C:\Nope"), None);
    }

    #[test]
    fn putting_it_back_adds_it_at_the_end_and_never_twice() {
        assert_eq!(with(r"C:\A;", r"C:\B").as_deref(), Some(r"C:\A;C:\B"));
        assert_eq!(with("", r"C:\B").as_deref(), Some(r"C:\B"));
        assert_eq!(with(LIST, r"c:\b\"), None);
    }

    #[test]
    fn only_the_two_keys_of_the_environment_hold_the_path() {
        assert!(is_environment(r"hkcu\environment"));
        assert!(is_environment(OF_THE_MACHINE));
        assert!(!is_environment(r"HKCU\Software\X"));
    }
}
