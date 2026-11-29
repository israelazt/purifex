//! What a folder is, only with proof: a name next to the files that its tool leaves, or a
//! place where a program is known to keep things. A name alone proves nothing. What each
//! category is, whose it is and what removing it would cost are data in `rules`.

mod rules;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use super::{Part, RawFolder};

pub use rules::CategoryKind;

/// A file whose presence in a folder is part of a proof.
pub const CARGO_TOML: u8 = 1;
pub const CACHEDIR_TAG: u8 = 2;
pub const PACKAGE_JSON: u8 = 4;

/// The proof a file of this name gives, if it gives any.
pub fn mark_of(file_name: &str) -> u8 {
    [
        ("Cargo.toml", CARGO_TOML),
        ("CACHEDIR.TAG", CACHEDIR_TAG),
        ("package.json", PACKAGE_JSON),
    ]
    .iter()
    .find(|(name, _)| file_name.eq_ignore_ascii_case(name))
    .map_or(0, |(_, mark)| *mark)
}

/// Whose what is in a category is, which says what may be suggested about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Class {
    /// A tool makes it again.
    Regenerable,
    /// Only the person knows whether they still need it.
    Yours,
    /// Windows takes care of it.
    Windows,
    /// Shown only: it is not known what can go.
    Unknown,
}

impl Class {
    pub fn label(self) -> &'static str {
        match self {
            Self::Regenerable => "Se puede regenerar",
            Self::Yours => "Son tus archivos",
            Self::Windows => "De Windows",
            Self::Unknown => "Solo se muestra",
        }
    }
}

/// The folders of this computer that known places hang from. Empty: not known.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Places {
    pub profile: String,
    pub local_app_data: String,
    pub windows: String,
    /// The root of the system's volume (`C:\`).
    pub system_root: String,
}

/// Everything of one category found by a scan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Category {
    pub kind: CategoryKind,
    pub class: Class,
    pub bytes: u64,
    /// How many folders matched; what is inside one of them is not counted again.
    pub folders: u64,
    /// The biggest of those folders (for Purifex's own data, what is inside it).
    pub places: Vec<Part>,
}

/// How many folders of each category are kept by name.
const PLACES_KEPT: usize = 15;

fn path_of(folders: &[RawFolder], mut at: usize) -> String {
    let mut names = Vec::new();
    while let Some(parent) = folders[at].parent {
        names.push(folders[at].name.as_str());
        at = parent;
    }
    names
        .iter()
        .rev()
        .fold(folders[at].name.clone(), |base, name| {
            super::tree::join(&base, name)
        })
}

/// The bytes of each folder with everything under it.
fn totals(folders: &[RawFolder]) -> Vec<u64> {
    let mut total: Vec<u64> = folders.iter().map(|f| f.bytes).collect();
    for at in (1..folders.len()).rev() {
        if let Some(parent) = folders[at].parent {
            total[parent] += total[at];
        }
    }
    total
}

/// What each folder is, for the outermost ones only: what is inside a match belongs to it.
fn matches(folders: &[RawFolder], places: &Places) -> Vec<(usize, CategoryKind)> {
    let known = rules::Known::new(places, folders.first().map_or("", |f| &f.name));
    // For each folder: whether it is inside a match, and how far into a known place it is.
    let mut inside = vec![false; folders.len()];
    let mut node = vec![None; folders.len()];
    if let Some(first) = node.first_mut() {
        *first = Some(rules::Known::ROOT);
    }
    let mut found = Vec::new();
    for (at, folder) in folders.iter().enumerate() {
        if let Some(parent) = folder.parent {
            node[at] = node[parent].and_then(|n| known.child(n, &folder.name));
            inside[at] = inside[parent];
        }
        if inside[at] {
            continue;
        }
        let beside = folder.parent.map_or(0, |p| folders[p].marks);
        let kind = node[at]
            .and_then(|n| known.kind(n))
            .or_else(|| rules::by_proof(&folder.name, folder.marks, beside));
        if let Some(kind) = kind {
            found.push((at, kind));
            inside[at] = true;
        }
    }
    found
}

/// The categories of a walk, the one that takes most first.
pub fn categorize(folders: &[RawFolder], places: &Places) -> Vec<Category> {
    let total = totals(folders);
    let found = matches(folders, places);
    let mut all: Vec<Category> = CategoryKind::ALL
        .into_iter()
        .filter_map(|kind| of_kind(folders, &total, &found, kind))
        .collect();
    all.sort_by_key(|c| std::cmp::Reverse(c.bytes));
    all
}

fn of_kind(
    folders: &[RawFolder],
    total: &[u64],
    found: &[(usize, CategoryKind)],
    kind: CategoryKind,
) -> Option<Category> {
    let mut mine: Vec<usize> = found
        .iter()
        .filter(|(_, k)| *k == kind)
        .map(|(at, _)| *at)
        .collect();
    let bytes: u64 = mine.iter().map(|at| total[*at]).sum();
    if bytes == 0 {
        return None;
    }
    let count = mine.len() as u64;
    if kind.breaks_down() {
        mine = (0..folders.len())
            .filter(|at| folders[*at].parent.is_some_and(|p| mine.contains(&p)))
            .collect();
    }
    mine.sort_by_key(|at| std::cmp::Reverse(total[*at]));
    let places = mine
        .into_iter()
        .take(PLACES_KEPT)
        .filter(|at| total[*at] > 0)
        .map(|at| Part {
            path: path_of(folders, at),
            bytes: total[at],
            rest: false,
        })
        .collect();
    Some(Category {
        kind,
        class: kind.class(),
        bytes,
        folders: count,
        places,
    })
}
