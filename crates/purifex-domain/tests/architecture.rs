//! Guards of the architecture (see `ARCHITECTURE.md`). They fail when
//! someone breaks a rule the design depends on, so the rules do not rot.

use purifex_domain::windows_tools::WindowsTool;
use std::fs;
use std::path::{Path, PathBuf};

/// The root folder of the workspace.
fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

/// Where a crate lives: the libraries under `crates/`, the programs under `apps/`.
fn crate_dir(krate: &str) -> PathBuf {
    let app = workspace().join("apps").join(krate);
    if app.is_dir() {
        app
    } else {
        workspace().join("crates").join(krate)
    }
}

/// Every folder with Rust sources of the workspace.
fn source_roots() -> Vec<PathBuf> {
    ["crates", "apps"]
        .iter()
        .map(|d| workspace().join(d))
        .filter(|d| d.is_dir())
        .collect()
}

/// Names of the crates a manifest depends on (all `[*dependencies]` tables).
fn dependencies_of(krate: &str) -> Vec<String> {
    let manifest = crate_dir(krate).join("Cargo.toml");
    let text = fs::read_to_string(&manifest).unwrap();
    let mut in_dependencies = false;
    let mut names = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            let table = line.trim_matches(|c| c == '[' || c == ']');
            in_dependencies = table == "dependencies"
                || table == "build-dependencies"
                || table.ends_with(".dependencies");
        } else if in_dependencies && !line.starts_with('#') {
            let is_entry = line.contains('=') && !line.starts_with('"') && !line.starts_with(' ');
            if let (true, Some(name)) = (is_entry, line.split(['=', '.', ' ']).next()) {
                if !name.is_empty() && !name.starts_with("Win32_") {
                    names.push(name.to_string());
                }
            }
        }
    }
    names.sort();
    names.dedup();
    names
}

#[test]
fn each_crate_depends_only_on_what_the_layers_allow() {
    // crate -> every dependency it may have. Dependencies go only downward:
    // domain <- platform, app <- the binary.
    let allowed: [(&str, &[&str]); 6] = [
        ("purifex-domain", &["serde", "serde_json"]),
        (
            "purifex-platform",
            &["purifex-domain", "windows", "windows-numerics"],
        ),
        ("purifex-app", &["purifex-domain", "serde_json"]),
        // The look: draws from the model through ports, knows no system.
        ("purifex-ui", &["purifex-domain"]),
        (
            "purifex",
            &[
                "purifex-domain",
                "purifex-platform",
                "purifex-app",
                "purifex-ui",
            ],
        ),
        // A test app that installs for real: it needs nothing from the others.
        ("fex-sonda", &[]),
    ];
    for (krate, may) in allowed {
        assert!(
            may.is_empty() || !dependencies_of(krate).is_empty(),
            "no dependencies read for {krate}: the parser is broken"
        );
        for dep in dependencies_of(krate) {
            assert!(
                may.contains(&dep.as_str()),
                "{krate} must not depend on {dep} (allowed: {may:?})"
            );
        }
    }
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Lines with code in the production part of a file (before its
/// `#[cfg(test)] mod tests`).
fn production_lines(text: &str) -> usize {
    before_the_tests_module(text)
        .lines()
        .filter(|l| !l.trim().is_empty())
        .count()
}

#[test]
fn no_source_file_is_too_big() {
    const LIMIT: usize = 400;
    const TESTS_LIMIT: usize = 1000;
    let mut files = Vec::new();
    for root in source_roots() {
        rust_files(&root, &mut files);
    }
    let mut too_big = Vec::new();
    for path in files {
        let relative = path.strip_prefix(workspace()).unwrap().to_path_buf();
        // Examples and integration tests are not product code.
        if relative.components().any(|c| {
            let c = c.as_os_str();
            c == "examples" || c == "tests" && !relative.ends_with("tests.rs")
        }) {
            continue;
        }
        let text = fs::read_to_string(&path).unwrap();
        let (count, limit) = if path.file_name().is_some_and(|n| n == "tests.rs") {
            (
                text.lines().filter(|l| !l.trim().is_empty()).count(),
                TESTS_LIMIT,
            )
        } else {
            (production_lines(&text), LIMIT)
        };
        if count > limit {
            too_big.push(format!(
                "{} has {count} lines (limit {limit})",
                relative.display()
            ));
        }
    }
    assert!(
        too_big.is_empty(),
        "split these files:\n{}",
        too_big.join("\n")
    );
}

/// The part of a file before its `#[cfg(test)] mod tests`. Other items marked
/// `#[cfg(test)]` (a helper module declared in `lib.rs`, say) do not end the
/// production code.
fn before_the_tests_module(text: &str) -> &str {
    let mut from = 0;
    while let Some(found) = text[from..].find("#[cfg(test)]") {
        let at = from + found;
        let after = text[at + "#[cfg(test)]".len()..].trim_start();
        // `mod tests;` only declares a file of tests: the production code goes on below.
        let opens = after
            .strip_prefix("mod tests")
            .is_some_and(|rest| rest.trim_start().starts_with('{'));
        if opens {
            return &text[..at];
        }
        from = at + 1;
    }
    text
}

/// Where the program may still print straight to the console, and why. Every
/// other message goes through the log (`log_info!`, `log_warn!`, `log_error!`),
/// which reaches the file and, when there is one, the console.
const PRINT_EXCEPTIONS: [(&str, &str); 3] = [
    (
        "apps/purifex/build.rs",
        "cargo is told how to link through the standard output",
    ),
    (
        "apps/purifex/src/main.rs",
        "the report is the program's output: it goes to the standard output, for people and scripts",
    ),
    (
        "apps/fex-sonda/src/say.rs",
        "a test tool that talks through the console: everything it prints goes through this file",
    ),
];

#[test]
fn production_code_logs_instead_of_printing() {
    let mut files = Vec::new();
    for root in source_roots() {
        rust_files(&root, &mut files);
    }
    let mut offenders = Vec::new();
    for path in files {
        let relative = path.strip_prefix(workspace()).unwrap().to_path_buf();
        let shown = relative.to_string_lossy().replace('\\', "/");
        // Examples and tests may print; so may the files listed above.
        if relative
            .components()
            .any(|c| c.as_os_str() == "examples" || c.as_os_str() == "tests")
            || shown.ends_with("/tests.rs")
            || PRINT_EXCEPTIONS
                .iter()
                .any(|(allowed, _)| shown.ends_with(allowed))
        {
            continue;
        }
        let text = fs::read_to_string(&path).unwrap();
        let production = before_the_tests_module(&text);
        for (number, line) in production.lines().enumerate() {
            let code = line.split("//").next().unwrap_or("");
            if ["println!(", "eprintln!(", "print!(", "eprint!("]
                .iter()
                .any(|p| code.contains(p))
            {
                offenders.push(format!("{shown}:{}", number + 1));
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "use log_info!/log_warn!/log_error! instead of printing (or add an exception with its reason):\n{}",
        offenders.join("\n")
    );
}

#[test]
fn only_the_tests_module_ends_the_production_code() {
    let file = "fn a() {}
#[cfg(test)]
mod testing;
fn b() {}
#[cfg(test)]
mod tests {
fn c() {}
}
";
    let production = before_the_tests_module(file);
    assert!(production.contains("fn b()"));
    assert!(!production.contains("fn c()"));
    assert_eq!(before_the_tests_module("fn only() {}"), "fn only() {}");
    let declared = "#[cfg(test)]
mod tests;
fn after() {}
";
    assert!(before_the_tests_module(declared).contains("fn after()"));
}

#[test]
fn unsafe_lives_only_in_platform() {
    let mut files = Vec::new();
    for root in source_roots() {
        rust_files(&root, &mut files);
    }
    let mut offenders = Vec::new();
    for path in files {
        let relative = path.strip_prefix(workspace()).unwrap().to_path_buf();
        let shown = relative.to_string_lossy().replace('\\', "/");
        // Tests and examples are not product code (and this file names the keywords).
        // The test app has no dependencies: its one call to Windows is declared by hand.
        if shown.starts_with("crates/purifex-platform/")
            || shown == "apps/fex-sonda/src/neighbour.rs"
            || relative
                .components()
                .any(|c| c.as_os_str() == "tests" || c.as_os_str() == "examples")
        {
            continue;
        }
        let text = fs::read_to_string(&path).unwrap();
        for (number, line) in text.lines().enumerate() {
            let code = line.split("//").next().unwrap_or("");
            if ["unsafe {", "unsafe fn", "unsafe impl", "unsafe extern"]
                .iter()
                .any(|p| code.contains(p))
            {
                offenders.push(format!("{shown}:{}", number + 1));
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "unsafe code belongs in purifex-platform, behind a port:
{}",
        offenders.join(
            "
"
        )
    );
}

/// The production files that may start a program or load a library, and why. A list of
/// files, not of ways of writing it: there is always one more way.
const MAY_START_PROGRAMS: [(&str, &str); 8] = [
    (
        "src/system_tools.rs",
        "the tools of Windows, by their whole path",
    ),
    (
        "src/app_cleanup/launcher.rs",
        "the registered uninstaller; with rights, only by a whole path",
    ),
    (
        "src/app_cleanup/as_the_person.rs",
        "that same uninstaller, without the rights",
    ),
    (
        "src/install_monitor/runner.rs",
        "the installer the person chose, by its path",
    ),
    ("src/browser.rs", "only `https://` and folders that exist"),
    ("src/regedit.rs", "`regedit` by the path of `system_tools`"),
    (
        "src/elevation.rs",
        "Purifex itself (`current_exe`), with `runas`",
    ),
    (
        "src/sampler/nvml.rs",
        "`nvml.dll` from `System32` or by its whole path",
    ),
];

/// The line without its comment. A `//` inside a string is not one: an even number of
/// quotes comes before a real comment.
fn without_comment(line: &str) -> &str {
    let quotes = |before: &str| before.replace("\\\"", "").matches('"').count();
    line.match_indices("//")
        .find(|(at, _)| quotes(&line[..*at]) % 2 == 0)
        .map_or(line, |(at, _)| &line[..at])
}

/// A wide string written in the code that names a program or a library without its path:
/// Windows would look for it. No file may write one, listed or not.
fn names_a_program_or_library(code: &str) -> bool {
    [
        "w!(\"",
        "w!(r\"",
        "h!(\"",
        "h!(r\"",
        "HSTRING::from(\"",
        "HSTRING::from(r\"",
    ]
    .iter()
    .any(|opening| {
        code.split(opening).skip(1).any(|rest| {
            let text = rest.split('"').next().unwrap_or("").to_lowercase();
            let alone = !text.contains(['\\', '/']);
            let loadable = text.ends_with(".exe") || text.ends_with(".dll");
            alone && (loadable || WindowsTool::named(&text).is_some())
        })
    })
}

/// Whether the line of code can start a program or load a library.
fn starts_or_loads_code(line: &str) -> bool {
    let code = without_comment(line);
    // `CommandExt` only adds flags to a command that is made elsewhere.
    let code = code.replace("process::CommandExt", "");
    [
        "Command::new(",
        "process::Command",
        "ShellExecute",
        "CreateProcess",
        "LoadLibrary",
        "WinExec",
    ]
    .iter()
    .any(|word| code.contains(word))
        || (code.contains("process::{") && code.contains("Command"))
        || names_a_program_or_library(&code)
}

/// The production code of each file of the program, by its path: tests and the test app do
/// not run with the rights of the person's Purifex.
fn what_may_run_with_the_persons_rights() -> Vec<(String, String)> {
    let mut files = Vec::new();
    for root in source_roots() {
        rust_files(&root, &mut files);
    }
    files
        .into_iter()
        .filter_map(|path| {
            let relative = path.strip_prefix(workspace()).unwrap().to_path_buf();
            let shown = relative.to_string_lossy().replace('\\', "/");
            let apart = relative
                .components()
                .any(|c| c.as_os_str() == "examples" || c.as_os_str() == "tests")
                || shown.ends_with("/tests.rs")
                || shown.starts_with("apps/fex-sonda/");
            let text = fs::read_to_string(&path).unwrap();
            (!apart).then(|| (shown, before_the_tests_module(&text).to_string()))
        })
        .collect()
}

#[test]
fn only_the_listed_files_start_programs_or_load_libraries() {
    let mut offenders = Vec::new();
    let mut named = Vec::new();
    let mut used = Vec::new();
    for (shown, production) in what_may_run_with_the_persons_rights() {
        let lines_that = |found: fn(&str) -> bool| -> Vec<usize> {
            production
                .lines()
                .enumerate()
                .filter(|(_, line)| found(line))
                .map(|(number, _)| number + 1)
                .collect()
        };
        let alone = lines_that(|line| names_a_program_or_library(without_comment(line)));
        named.extend(alone.iter().map(|n| format!("{shown}:{n}")));
        let lines = lines_that(starts_or_loads_code);
        let allowed = MAY_START_PROGRAMS
            .iter()
            .find(|(file, _)| shown == format!("crates/purifex-platform/{file}"));
        match allowed {
            Some((file, _)) if !lines.is_empty() => used.push(*file),
            Some(_) => {}
            None => offenders.extend(lines.iter().map(|n| format!("{shown}:{n}"))),
        }
    }
    assert!(
        named.is_empty(),
        "a program or library is named without its path, in no file may it be:\n{}",
        named.join("\n")
    );
    assert!(
        offenders.is_empty(),
        "start programs of Windows with `system_tools`, or add the file to MAY_START_PROGRAMS with its reason:\n{}",
        offenders.join("\n")
    );
    let stale: Vec<&str> = MAY_START_PROGRAMS
        .iter()
        .map(|(file, _)| *file)
        .filter(|file| !used.contains(file))
        .collect();
    assert!(
        stale.is_empty(),
        "these no longer need to be listed: {stale:?}"
    );
}

#[test]
fn every_way_of_naming_a_program_that_slipped_by_is_seen() {
    for line in [
        r#"Command::new(r"reg")"#,
        "Command::new(REG)",
        r#"Command::new(format!("{x}"))"#,
        r#"Command::new(String::from("reg"))"#,
        r#"w!("regedit")"#,
        r#"w!("nvml.dll")"#,
        r#"HSTRING::from("cmd.exe")"#,
        r##"w!(r"regedit")"##,
        r#"h!("cmd.exe")"#,
        r##"h!(r"cmd.exe")"##,
        r##"HSTRING::from(r"cmd.exe")"##,
        r#"let u = "https://x"; Command::new("reg")"#,
        "use std::process::Command as C;",
        "use std::process::{Command as C, Stdio};",
    ] {
        assert!(starts_or_loads_code(line), "{line}");
    }
    for harmless in [
        r#"// Command::new("x")"#,
        "use std::os::windows::process::CommandExt;",
        r#"w!("Purifex")"#,
        r##"w!(r"C:\Windows\regedit.exe")"##,
        r#"name.ends_with(".exe")"#,
    ] {
        assert!(!starts_or_loads_code(harmless), "{harmless}");
    }
    // In a listed file (`regedit.rs`) the first rule only marks it as used: this one still
    // refuses the line.
    assert!(names_a_program_or_library(
        r#"ShellExecuteW(None, verb, w!("cmd.exe"))"#
    ));
}
