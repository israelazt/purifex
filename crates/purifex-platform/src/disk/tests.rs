//! The walk over a real temporary folder with the cases of task 1.1: a hard link, a sparse
//! file, compressed files, a junction and a path over 260 characters.

use std::path::{Path, PathBuf};
use std::process::Command;

use purifex_domain::disk::{DiskWalker, ScanTree, Volumes, WalkWatch, Walked};

use super::{win, WindowsDiskWalker, WindowsVolumes};

const MIB: usize = 1 << 20;

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("purifex-disk-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn file(&self, name: &str, bytes: usize) -> PathBuf {
        let path = self.0.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        // Not all zeros: what compresses to nothing would hide a wrong size.
        let data: Vec<u8> = (0..bytes).map(|i| (i * 31 + i / 251) as u8).collect();
        std::fs::write(&path, data).unwrap();
        path
    }

    fn walk(&self) -> Walked {
        WindowsDiskWalker
            .walk(self.0.to_str().unwrap(), &WalkWatch::default())
            .unwrap()
            .unwrap()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn run(program: &str, args: &[&str]) {
    let done = Command::new(program).args(args).output().unwrap();
    assert!(done.status.success(), "{program} {args:?}: {done:?}");
}

fn on_disk(path: &Path) -> u64 {
    win::size_on_disk(path).unwrap()
}

/// A sparse file, one compressed by NTFS and one compressed the way Windows compresses itself.
fn files_that_take_less(scratch: &Scratch) -> [PathBuf; 3] {
    let sparse = scratch.0.join("sparse.bin");
    std::fs::write(&sparse, b"").unwrap();
    run("fsutil", &["sparse", "setflag", sparse.to_str().unwrap()]);
    let file = std::fs::OpenOptions::new()
        .write(true)
        .open(&sparse)
        .unwrap();
    file.set_len(16 * MIB as u64).unwrap();
    drop(file);

    let compressed = scratch.file("compressed.bin", MIB);
    run("compact", &["/c", compressed.to_str().unwrap()]);
    let wof = scratch.file("wof.bin", MIB);
    run("compact", &["/c", "/exe:xpress4k", wof.to_str().unwrap()]);
    [sparse, compressed, wof]
}

#[test]
fn each_file_counts_once_with_what_it_takes_on_disk_and_a_junction_is_not_followed() {
    let scratch = Scratch::new("cases");
    let linked = scratch.file(r"a\linked.bin", MIB);
    std::fs::create_dir_all(scratch.0.join("b")).unwrap();
    std::fs::hard_link(&linked, scratch.0.join(r"b\other_name.bin")).unwrap();

    let [sparse, compressed, wof] = files_that_take_less(&scratch);

    // A junction to a folder with a file: following it would count that file twice.
    let target = scratch.file(r"target\inside.bin", MIB);
    let junction = scratch.0.join("junction");
    run(
        "cmd",
        &[
            "/c",
            "mklink",
            "/J",
            junction.to_str().unwrap(),
            target.parent().unwrap().to_str().unwrap(),
        ],
    );

    let long = ["d".repeat(100), "e".repeat(100), "f".repeat(100)].join(r"\");
    let deep = PathBuf::from(format!(r"\\?\{}\{long}", scratch.0.display()));
    std::fs::create_dir_all(&deep).unwrap();
    std::fs::write(deep.join("deep.bin"), vec![7u8; MIB]).unwrap();

    assert_eq!(target.parent(), Some(scratch.0.join("target").as_path()));

    let walked = scratch.walk();
    for folder in ["a", "b", "target"] {
        assert!(walked.folders.iter().any(|f| f.name == folder), "{folder}");
    }
    let expected: u64 = [&linked, &sparse, &compressed, &wof, &target]
        .iter()
        .map(|p| on_disk(p))
        .sum::<u64>()
        + MIB as u64;
    let tree = ScanTree::build(walked.folders.clone(), 0);
    assert_eq!(tree.bytes(), expected);
    assert_eq!(tree.files(), 6, "the two names of one file count once");
    assert_eq!(walked.repeated_names, 1);
    assert_eq!(walked.repeated_bytes, MIB as u64);
    assert_eq!(walked.links, 1);
    assert!(walked.unreadable.is_empty(), "{:?}", walked.unreadable);
    assert!(on_disk(&sparse) < MIB as u64, "a sparse file takes little");
    assert!(walked.folders.iter().any(|f| f.name == "f".repeat(100)));
}

#[test]
fn the_progress_is_told_and_a_cancelled_walk_gives_nothing() {
    let scratch = Scratch::new("watch");
    scratch.file(r"a\one.bin", 65_536);
    scratch.file("two.bin", 65_536);
    let watch = WalkWatch::default();
    let root = scratch.0.to_str().unwrap();
    WindowsDiskWalker.walk(root, &watch).unwrap().unwrap();
    let told = watch.progress(5, 0);
    assert_eq!((told.files, told.bytes), (2, 131_072));
    // What is under a folder near the root counts in it, and the loose file in the root.
    let places: Vec<_> = told.largest.iter().map(|p| p.bytes).collect();
    assert_eq!(places, [65_536, 65_536]);
    assert!(
        told.largest.iter().any(|p| p.path.ends_with(r"\a")),
        "{told:?}"
    );

    let watch = WalkWatch::default();
    watch.cancel();
    assert_eq!(WindowsDiskWalker.walk(root, &watch).unwrap(), None);
}

#[test]
fn a_root_that_cannot_be_read_is_an_error() {
    let missing = std::env::temp_dir().join("purifex-disk-does-not-exist");
    let error = WindowsDiskWalker
        .walk(missing.to_str().unwrap(), &WalkWatch::default())
        .unwrap_err();
    assert!(error.contains("no se puede leer"), "{error}");
}

#[test]
fn only_the_root_of_a_volume_has_a_size_to_compare_with() {
    let root = WindowsVolumes.system_root();
    let volume = WindowsVolumes.use_of(&root).unwrap().unwrap();
    assert!(volume.total > volume.free && volume.free > 0);
    assert_eq!(WindowsVolumes.use_of(r"C:\Windows").unwrap(), None);
}

#[test]
fn the_walk_notes_the_proof_files_of_each_folder() {
    use purifex_domain::disk::category::{CACHEDIR_TAG, CARGO_TOML};
    let scratch = Scratch::new("marks");
    scratch.file(r"p\Cargo.toml", 10);
    scratch.file(r"p\target\CACHEDIR.TAG", 10);
    scratch.file(r"p\target\Cargo.toml.bak", 10);
    let walked = scratch.walk();
    let marks = |name: &str| {
        walked
            .folders
            .iter()
            .find(|f| f.name == name)
            .unwrap()
            .marks
    };
    assert_eq!((marks("p"), marks("target")), (CARGO_TOML, CACHEDIR_TAG));
}
