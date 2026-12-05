//! The folders of the app in the `PATH` of Windows: finding them, taking one out and putting
//! it back. The list is read and written whole, with the type it had.

use purifex_domain::app_traces::{Candidate, TraceKind};
use purifex_domain::path_list::{self, VALUE};
use purifex_domain::ports::ALREADY_GONE;
use purifex_domain::reference::path_refers_to;
use purifex_domain::seeds::Seeds;

use super::expand;
use super::registry_write::{self, RawValue};

/// The folders of `PATH`, in the person's list and in the machine's, that are in the app's.
pub fn find_path_entries(seeds: &Seeds) -> Result<Vec<Candidate>, String> {
    entries_in(&[path_list::OF_THE_USER, path_list::OF_THE_MACHINE], seeds)
}

fn entries_in(keys: &[&str], seeds: &Seeds) -> Result<Vec<Candidate>, String> {
    let Some(folder) = seeds.folder.as_deref() else {
        return Ok(Vec::new());
    };
    let mut found = Vec::new();
    for key in keys {
        // A user without a `PATH` of their own is not a list that could not be read.
        if registry_write::read_value_raw(key, VALUE) == Err(registry_write::RegError::NotFound) {
            continue;
        }
        let (_, list) = read(key).map_err(|why| format!("{key}: {why}"))?;
        for entry in path_list::folders(&list) {
            let written_out = expand(entry);
            if path_refers_to(&written_out, folder) {
                found.push(Candidate {
                    kind: TraceKind::PathEntry,
                    location: (*key).to_string(),
                    value: Some(entry.to_string()),
                    text: Some(written_out),
                    ..Default::default()
                });
            }
        }
    }
    Ok(found)
}

/// The list of a key, with its value as stored (for its type).
fn read(key: &str) -> Result<(RawValue, String), String> {
    let raw = registry_write::read_value_raw(key, VALUE).map_err(|e| e.message())?;
    let wide: Vec<u16> = raw
        .data
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .take_while(|unit| *unit != 0)
        .collect();
    let list = String::from_utf16(&wide).map_err(|_| "el PATH no se puede leer".to_string())?;
    Ok((raw, list))
}

fn write(key: &str, kind: u32, list: &str) -> Result<(), String> {
    let data = list
        .encode_utf16()
        .chain(std::iter::once(0))
        .flat_map(u16::to_le_bytes)
        .collect();
    registry_write::set_value_raw(key, VALUE, &RawValue { kind, data }).map_err(|e| e.message())
}

/// Takes `entry` out of the list of the key. `keep` is given the whole list as it was before
/// anything is touched, to save it. Telling the open programs is the caller's.
pub fn take_out(
    key: &str,
    entry: &str,
    keep: impl FnOnce(&RawValue) -> Result<(), String>,
) -> Result<(), String> {
    let (raw, list) = read(key)?;
    let rest = path_list::without(&list, entry).ok_or(ALREADY_GONE)?;
    keep(&raw)?;
    write(key, raw.kind, &rest)
}

/// Adds `entry` back at the end of the list of the key.
pub fn put_back(key: &str, entry: &str) -> Result<(), String> {
    let (raw, list) = read(key)?;
    let whole = path_list::with(&list, entry).ok_or("esa carpeta ya está en el PATH")?;
    write(key, raw.kind, &whole)?;
    if path_list::is_environment(key) {
        registry_write::announce_environment();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::registry_write::{delete_key_tree, set_value_raw};
    use super::*;

    /// A made up list in a scratch key: the real `PATH` is never written by a test.
    #[test]
    fn the_folder_of_the_app_is_found_taken_out_and_put_back_keeping_the_type() {
        let key = format!(r"HKCU\Software\PurifexTest\path_{}", std::process::id());
        let list = r"C:\Windows;C:\Tools\Zed\bin;C:\Tools\ZedTwo";
        // 2: a text with variables (`REG_EXPAND_SZ`).
        let expanding = RawValue {
            kind: 2,
            data: RawValue::utf16_bytes(list, 1),
        };
        set_value_raw(&key, VALUE, &expanding).unwrap();
        let seeds = Seeds::new(Some(r"C:\Tools\Zed"), &[], &[]);
        let found = entries_in(&[&key], &seeds).unwrap();
        let mut saved = None;
        let out = take_out(&key, r"C:\Tools\Zed\bin", |raw| {
            saved = Some(raw.clone());
            Ok(())
        });
        let after = read(&key);
        let again = take_out(&key, r"C:\Tools\Zed\bin", |_| Ok(()));
        let back = put_back(&key, r"C:\Tools\Zed\bin").and_then(|()| read(&key));
        delete_key_tree(&key).unwrap();
        assert_eq!(found.len(), 1, "the neighbour with a longer name stays");
        assert_eq!(found[0].value.as_deref(), Some(r"C:\Tools\Zed\bin"));
        out.unwrap();
        assert_eq!(saved, Some(expanding));
        let (raw, rest) = after.unwrap();
        assert_eq!(
            (raw.kind, rest.as_str()),
            (2, r"C:\Windows;C:\Tools\ZedTwo")
        );
        assert_eq!(again, Err(ALREADY_GONE.to_string()));
        assert!(back.unwrap().1.ends_with(r";C:\Tools\Zed\bin"));
    }
}
