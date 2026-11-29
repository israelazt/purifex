//! The `disk scan` order: reads its options, starts the scan and waits for it, telling how
//! far it is.

use std::time::Duration;

use purifex_domain::disk::{bytes_text, DiskState};

use crate::command::Command;
use crate::outcome::Outcome;
use crate::services::Services;

/// The time between two lines of progress.
const TELL_EVERY: Duration = Duration::from_secs(5);

/// `disk scan [--root FOLDER] [--json]`.
pub fn parse<'a>(mut args: impl Iterator<Item = &'a str>) -> Result<Command, String> {
    match args.next() {
        Some("scan") => {}
        Some(other) => return Err(format!("orden desconocida: disk {other}")),
        None => return Err("falta la orden: purifex disk scan".into()),
    }
    let (mut root, mut json) = (None, false);
    while let Some(arg) = args.next() {
        match arg {
            "--json" => json = true,
            "--root" => {
                root = Some(args.next().ok_or("--root: falta la carpeta")?.to_string());
            }
            other => return Err(format!("opción desconocida: {other}")),
        }
    }
    Ok(Command::Disk { root, json })
}

pub fn run(
    services: &mut dyn Services,
    root: Option<&str>,
    json: bool,
    progress: &mut dyn FnMut(&str),
) -> Result<Outcome, String> {
    services.start_disk_scan(root)?;
    loop {
        match services.poll_disk_scan(TELL_EVERY) {
            DiskState::Scanning {
                files,
                bytes,
                seconds,
            } => {
                // What a script reads must be the JSON and nothing else.
                if !json {
                    progress(&format!(
                        "Analizando… {files} archivos, {} ({seconds} s)",
                        bytes_text(bytes)
                    ));
                }
            }
            DiskState::Done(report) => return Ok(Outcome::Disk(report)),
            DiskState::Failed(why) => return Err(format!("No se pudo analizar: {why}")),
            DiskState::Cancelled | DiskState::NotAsked => {
                return Err("El análisis no terminó".into())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_order_takes_a_folder_and_json_and_refuses_what_it_does_not_know() {
        assert_eq!(
            parse(["scan"].into_iter()),
            Ok(Command::Disk {
                root: None,
                json: false
            })
        );
        assert_eq!(
            parse(["scan", "--root", r"D:\x", "--json"].into_iter()),
            Ok(Command::Disk {
                root: Some(r"D:\x".into()),
                json: true
            })
        );
        for wrong in [&["scan", "--root"][..], &["clean"], &[], &["scan", "--yes"]] {
            assert!(parse(wrong.iter().copied()).is_err(), "{wrong:?}");
        }
    }
}
