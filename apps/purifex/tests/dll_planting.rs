//! The libraries the `.exe` imports are loaded by Windows before `main`. Linked as it is, it
//! only looks for them in `System32`: a library left next to Purifex, where any program of the
//! user can write, is never run inside it (and with administrator rights, if it has them).

#![cfg(windows)]

use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

/// Long enough for `--version`; a loader that stops to show a message never ends by itself.
const LIMIT: Duration = Duration::from_secs(20);

/// Runs it with an argument that changes nothing and says its exit code.
fn exit_code(program: &Path) -> Option<i32> {
    let mut child = Command::new(program)
        .arg("--version")
        .spawn()
        .expect("start the copy");
    let began = Instant::now();
    while began.elapsed() < LIMIT {
        if let Some(status) = child.try_wait().expect("wait for the copy") {
            return status.code();
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = child.kill();
    let _ = child.wait();
    None
}

fn a_library_next_to_it_is_not_loaded(built: &str) {
    let name = Path::new(built).file_name().expect("a file name");
    let folder = std::env::temp_dir().join(format!(
        "purifex-planting-{}-{}",
        std::process::id(),
        name.to_string_lossy()
    ));
    std::fs::create_dir_all(&folder).expect("a folder of its own");
    let program = folder.join(name);
    std::fs::copy(built, &program).expect("copy the program");
    let alone = exit_code(&program);
    // Not a library at all: loading it fails, so it shows whether Windows tries.
    std::fs::write(folder.join("dwmapi.dll"), [0u8; 64]).expect("the planted file");
    let beside_it = exit_code(&program);
    let _ = std::fs::remove_dir_all(&folder);
    assert_eq!(alone, Some(0), "{built} runs on its own");
    assert_eq!(beside_it, alone, "{built} loaded the library next to it");
}

#[test]
fn purifex_never_loads_a_library_left_next_to_it() {
    a_library_next_to_it_is_not_loaded(env!("CARGO_BIN_EXE_purifex"));
}

#[test]
fn nor_does_the_window_without_a_console() {
    a_library_next_to_it_is_not_loaded(env!("CARGO_BIN_EXE_purifexw"));
}
