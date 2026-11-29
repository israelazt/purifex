//! Where the person is looking in the result of a scan.

use super::{CategoryKind, Folder, ScanTree};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DiskTab {
    #[default]
    Largest,
    Folders,
    Categories,
}

/// What the person asks to look at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiskBrowse {
    Tab(DiskTab),
    /// The folder reached by these names from the root, in the list by folders.
    Into(Vec<String>),
    /// Opens (or closes) the folders of a category.
    Category(CategoryKind),
    /// Shows or hides the folders that could not be read.
    ToggleUnreadable,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DiskNav {
    pub tab: DiskTab,
    /// The names of the folders opened one inside the other, from the root.
    pub path: Vec<String>,
    pub unreadable_open: bool,
    /// The category whose folders are listed.
    pub category: Option<CategoryKind>,
}

impl DiskNav {
    pub fn apply(&mut self, change: DiskBrowse) {
        match change {
            DiskBrowse::Tab(tab) => self.tab = tab,
            DiskBrowse::Into(path) => (self.tab, self.path) = (DiskTab::Folders, path),
            DiskBrowse::Category(kind) => {
                self.category = (self.category != Some(kind)).then_some(kind);
            }
            DiskBrowse::ToggleUnreadable => self.unreadable_open = !self.unreadable_open,
        }
    }
}

impl ScanTree {
    /// The folder reached by these names from the root.
    pub fn folder_at(&self, names: &[String]) -> Option<&Folder> {
        names.iter().try_fold(&self.root, |folder, name| {
            folder
                .children
                .iter()
                .find(|c| c.name.to_lowercase() == name.to_lowercase())
        })
    }

    /// The whole path of the folder reached by these names; `None` if there is no such folder.
    pub fn path_of(&self, names: &[String]) -> Option<String> {
        self.folder_at(names)?;
        Some(names.iter().fold(self.root.name.clone(), |base, name| {
            super::tree::join(&base, name)
        }))
    }

    /// The names that lead from the root to the folder with this whole path.
    pub fn names_of(&self, path: &str) -> Option<Vec<String>> {
        let root = self.root.name.as_str();
        let start = path.get(..root.len())?;
        if !start.eq_ignore_ascii_case(root) {
            return None;
        }
        let below = &path[root.len()..];
        // `D:\x` must not take `D:\xy` for something inside it.
        if !root.ends_with('\\') && !below.is_empty() && !below.starts_with('\\') {
            return None;
        }
        let names: Vec<String> = below
            .split('\\')
            .filter(|n| !n.is_empty())
            .map(String::from)
            .collect();
        self.folder_at(&names).map(|_| names)
    }
}

#[cfg(test)]
mod tests {
    use super::super::RawFolder;
    use super::*;

    fn tree(root: &str) -> ScanTree {
        let folder = |parent, name: &str| RawFolder {
            parent,
            name: name.into(),
            bytes: 1,
            files: 1,
            marks: 0,
        };
        ScanTree::build(
            vec![
                folder(None, root),
                folder(Some(0), "a"),
                folder(Some(1), "b"),
            ],
            0,
        )
    }

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|n| (*n).to_string()).collect()
    }

    #[test]
    fn a_folder_is_reached_by_its_names_and_its_path_leads_back_to_them() {
        for (root, full) in [(r"C:\", r"C:\a\b"), (r"D:\x", r"D:\x\a\b")] {
            let tree = tree(root);
            let path = names(&["a", "b"]);
            assert_eq!(tree.path_of(&path).as_deref(), Some(full));
            assert_eq!(tree.names_of(full), Some(path));
            assert_eq!(tree.path_of(&[]).as_deref(), Some(root));
            assert_eq!(tree.names_of(root), Some(vec![]));
        }
    }

    #[test]
    fn what_is_not_in_the_tree_has_no_path() {
        let tree = tree(r"C:\");
        assert_eq!(tree.path_of(&names(&["a", "nope"])), None);
        assert_eq!(tree.path_of(&names(&[".."])), None);
        assert_eq!(tree.names_of(r"E:\a"), None);
        assert_eq!(
            tree.names_of(r"c:\A\B"),
            Some(names(&["A", "B"])),
            "any case"
        );
    }

    #[test]
    fn opening_a_folder_goes_to_the_list_by_folders() {
        let mut nav = DiskNav::default();
        nav.apply(DiskBrowse::Into(names(&["a"])));
        assert_eq!((nav.tab, &nav.path), (DiskTab::Folders, &names(&["a"])));
        nav.apply(DiskBrowse::Tab(DiskTab::Largest));
        assert_eq!(nav.path, names(&["a"]), "it is kept for the way back");
        nav.apply(DiskBrowse::ToggleUnreadable);
        assert!(nav.unreadable_open);
    }
}
