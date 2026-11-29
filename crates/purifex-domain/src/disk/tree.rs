//! The folders of a scan with what they take, added from the bottom up. Small folders are
//! added to their parent: no byte is lost, only the detail.

use serde::{Deserialize, Serialize};

/// A folder as the walk saw it: only what is directly inside it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RawFolder {
    /// Its position in the list; `None` for the root. A parent comes before its children.
    pub parent: Option<usize>,
    /// The name of the folder; for the root, its whole path.
    pub name: String,
    /// Bytes on disk of its own files.
    pub bytes: u64,
    pub files: u64,
    /// Which proof files it holds directly (see [`super::category`]).
    pub marks: u8,
}

/// A folder with everything under it.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Folder {
    pub name: String,
    /// Bytes on disk, everything under it included.
    pub bytes: u64,
    pub files: u64,
    /// The subfolders big enough to be kept, the biggest first.
    pub children: Vec<Folder>,
}

impl Folder {
    /// What is not in any kept subfolder: its own files and the small folders.
    pub fn rest(&self) -> u64 {
        self.bytes - self.children.iter().map(|c| c.bytes).sum::<u64>()
    }
}

/// A piece of the disk for the list of what takes most: a whole folder, or what a folder
/// has outside the subfolders listed apart. No two pieces share a byte.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Part {
    pub path: String,
    pub bytes: u64,
    /// Only what is left of the folder after its big subfolders.
    pub rest: bool,
}

impl Part {
    pub fn label(&self) -> String {
        if self.rest {
            format!("{} (archivos sueltos y carpetas pequeñas)", self.path)
        } else {
            self.path.clone()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ScanTree {
    pub root: Folder,
}

pub(super) fn join(base: &str, name: &str) -> String {
    format!("{}\\{name}", base.trim_end_matches('\\'))
}

impl ScanTree {
    /// Adds from the bottom up and keeps the folders of `keep_from` bytes or more.
    pub fn build(folders: Vec<RawFolder>, keep_from: u64) -> Self {
        let mut done: Vec<(Option<usize>, Folder)> = folders
            .into_iter()
            .map(|raw| {
                let folder = Folder {
                    name: raw.name,
                    bytes: raw.bytes,
                    files: raw.files,
                    children: Vec::new(),
                };
                (raw.parent, folder)
            })
            .collect();
        // Children come after their parents: from the end, each one is already complete.
        while done.len() > 1 {
            let Some((parent, mut folder)) = done.pop() else {
                break;
            };
            sort(&mut folder.children);
            let Some((_, up)) = parent.and_then(|p| done.get_mut(p)) else {
                continue;
            };
            up.bytes += folder.bytes;
            up.files += folder.files;
            if folder.bytes >= keep_from {
                up.children.push(folder);
            }
        }
        let mut root = done.pop().map(|(_, f)| f).unwrap_or_default();
        sort(&mut root.children);
        Self { root }
    }

    pub fn bytes(&self) -> u64 {
        self.root.bytes
    }

    pub fn files(&self) -> u64 {
        self.root.files
    }

    /// The `count` biggest pieces of the disk, without counting anything twice. A folder
    /// that holds more than one part in `count` of everything is opened into its subfolders.
    pub fn largest(&self, count: usize) -> Vec<Part> {
        let open_from = self.root.bytes / count.max(1) as u64;
        let mut parts = Vec::new();
        collect(&self.root, self.root.name.clone(), open_from, &mut parts);
        parts.retain(|p| p.bytes > 0);
        parts.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.path.cmp(&b.path)));
        parts.truncate(count);
        parts
    }
}

fn sort(folders: &mut [Folder]) {
    folders.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.name.cmp(&b.name)));
}

fn collect(folder: &Folder, path: String, open_from: u64, out: &mut Vec<Part>) {
    if folder.children.is_empty() || folder.bytes <= open_from {
        out.push(Part {
            path,
            bytes: folder.bytes,
            rest: false,
        });
        return;
    }
    for child in &folder.children {
        collect(child, join(&path, &child.name), open_from, out);
    }
    out.push(Part {
        path,
        bytes: folder.rest(),
        rest: true,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(parent: Option<usize>, name: &str, bytes: u64) -> RawFolder {
        RawFolder {
            parent,
            name: name.into(),
            bytes,
            files: 1,
            marks: 0,
        }
    }

    fn sample() -> Vec<RawFolder> {
        vec![
            raw(None, r"C:\", 5),
            raw(Some(0), "Users", 1),
            raw(Some(0), "Windows", 200),
            raw(Some(1), "ana", 2),
            raw(Some(3), "videos", 700),
            raw(Some(3), "notes", 3),
            raw(Some(5), "old", 4),
        ]
    }

    #[test]
    fn sizes_add_from_the_bottom_up_and_the_biggest_come_first() {
        let tree = ScanTree::build(sample(), 0);
        assert_eq!((tree.bytes(), tree.files()), (915, 7));
        let names: Vec<_> = tree.root.children.iter().map(|c| &c.name).collect();
        assert_eq!(names, ["Users", "Windows"]);
        assert_eq!(tree.root.children[0].bytes, 710);
    }

    #[test]
    fn trimming_the_small_folders_loses_detail_and_not_a_single_byte() {
        let whole = ScanTree::build(sample(), 0);
        for keep in [1, 8, 100, 10_000] {
            let trimmed = ScanTree::build(sample(), keep);
            assert_eq!(
                (trimmed.bytes(), trimmed.files()),
                (whole.bytes(), whole.files()),
                "keeping from {keep}"
            );
        }
        let trimmed = ScanTree::build(sample(), 100);
        let ana = &trimmed.root.children[0].children[0];
        assert_eq!(ana.children.len(), 1, "notes is too small to be kept");
        assert_eq!(ana.rest(), 9, "its own bytes, notes and what notes had");
    }

    #[test]
    fn the_largest_pieces_open_the_big_folders_and_never_count_a_byte_twice() {
        let tree = ScanTree::build(sample(), 100);
        let parts = tree.largest(20);
        assert_eq!(parts.iter().map(|p| p.bytes).sum::<u64>(), tree.bytes());
        assert_eq!(parts[0].path, r"C:\Users\ana\videos");
        assert!(!parts[0].rest);
        assert_eq!(parts[1].path, r"C:\Windows");
        assert!(parts
            .iter()
            .any(|p| p.rest && p.path == r"C:\Users\ana" && p.bytes == 9));
        assert_eq!(tree.largest(2).len(), 2);
    }

    #[test]
    fn a_folder_that_holds_little_of_the_whole_is_shown_whole() {
        let tree = ScanTree::build(sample(), 0);
        let parts = tree.largest(2);
        assert_eq!(parts[0].path, r"C:\Users\ana\videos");
        assert_eq!(parts[1].path, r"C:\Windows");
    }

    #[test]
    fn an_empty_walk_is_an_empty_tree() {
        let tree = ScanTree::build(Vec::new(), 0);
        assert_eq!(tree.bytes(), 0);
        assert!(tree.largest(20).is_empty());
    }
}
