//! Walks a root with either method and several threads, and counts.

use std::collections::HashSet;
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex};
use std::time::Instant;

use crate::win::{self, Entry};

const DIRECTORY: u32 = 0x10;
const REPARSE: u32 = 0x400;
/// Offline, recall on open, recall on data access: the content is not here.
const CLOUD_ONLY: u32 = 0x1000 | 0x4_0000 | 0x40_0000;
/// A reparse tag with this bit points somewhere else (junction, symlink).
const NAME_SURROGATE: u32 = 0x2000_0000;
const GIB: f64 = 1_073_741_824.0;
const MIB: f64 = 1_048_576.0;

#[derive(Clone, Copy, PartialEq)]
enum Method {
    Std,
    Handle,
}

/// How file ids are remembered to count each file once.
#[derive(Clone, Copy, PartialEq)]
enum Ids {
    None,
    Set,
    Vec,
    Records,
}

#[derive(Default)]
struct Totals {
    files: u64,
    folders: u64,
    unreadable: u64,
    links: u64,
    cloud: u64,
    logical: u64,
    allocated: u64,
    /// Files with content whose entry says they take nothing (WOF compression does).
    zero: u64,
    /// What `--ask-zero` found those files to take.
    zero_bytes: u64,
}

impl Totals {
    fn add(&mut self, other: &Totals) {
        self.files += other.files;
        self.folders += other.folders;
        self.unreadable += other.unreadable;
        self.links += other.links;
        self.cloud += other.cloud;
        self.logical += other.logical;
        self.allocated += other.allocated;
        self.zero += other.zero;
        self.zero_bytes += other.zero_bytes;
    }
}

/// An id with what is needed to take its repeats out of the tree at the end.
#[derive(Clone, Copy)]
struct Record {
    id: u64,
    allocated: u64,
    folder: u32,
}

#[derive(Default)]
struct Seen {
    set: HashSet<u64>,
    vec: Vec<u64>,
    records: Vec<Record>,
    repeated: u64,
    repeated_bytes: u64,
    /// Repeats whose two entries give different sizes: one of them is stale.
    disagree: u64,
}

impl Seen {
    fn take(&mut self, mode: Ids, folder: u32, batch: &[(u64, u64)]) {
        for &(id, allocated) in batch {
            match mode {
                Ids::None => {}
                Ids::Set => {
                    if !self.set.insert(id) {
                        self.repeated += 1;
                        self.repeated_bytes += allocated;
                    }
                }
                Ids::Vec => self.vec.push(id),
                Ids::Records => self.records.push(Record {
                    id,
                    allocated,
                    folder,
                }),
            }
        }
    }

    /// The sorted forms only know the repeats once the walk is over.
    fn settle(&mut self) {
        self.vec.sort_unstable();
        self.repeated += self.vec.windows(2).filter(|w| w[0] == w[1]).count() as u64;
        self.records.sort_unstable_by_key(|r| (r.id, r.folder));
        for pair in self.records.windows(2) {
            if pair[0].id == pair[1].id {
                self.repeated += 1;
                self.repeated_bytes += pair[1].allocated;
                self.disagree += u64::from(pair[0].allocated != pair[1].allocated);
            }
        }
    }
}

#[derive(Default)]
struct Queue {
    waiting: Vec<(PathBuf, u32)>,
    busy: usize,
    next_folder: u32,
}

struct Shared {
    method: Method,
    ids: Ids,
    ask_zero: bool,
    queue: Mutex<Queue>,
    wake: Condvar,
    seen: Mutex<Seen>,
}

impl Shared {
    /// The next folder, or `None` when nothing waits and nobody can add more.
    fn next(&self) -> Option<(PathBuf, u32)> {
        let mut queue = self.queue.lock().ok()?;
        loop {
            if let Some(found) = queue.waiting.pop() {
                queue.busy += 1;
                return Some(found);
            }
            if queue.busy == 0 {
                return None;
            }
            queue = self.wake.wait(queue).ok()?;
        }
    }

    fn done(&self, children: Vec<PathBuf>) {
        if let Ok(mut queue) = self.queue.lock() {
            for child in children {
                queue.next_folder += 1;
                let number = queue.next_folder;
                queue.waiting.push((child, number));
            }
            queue.busy -= 1;
        }
        self.wake.notify_all();
    }
}

/// What one folder holds: counted into `totals`; returns the folders to visit.
fn count(
    path: &Path,
    entries: &[Entry],
    totals: &mut Totals,
    ids: &mut Vec<(u64, u64)>,
    ask_zero: bool,
) -> Vec<PathBuf> {
    let mut children = Vec::new();
    for entry in entries {
        let directory = entry.attributes & DIRECTORY != 0;
        if entry.attributes & REPARSE != 0 && entry.reparse_tag & NAME_SURROGATE != 0 {
            totals.links += 1;
        } else if entry.attributes & CLOUD_ONLY != 0 {
            totals.cloud += 1;
        } else if directory {
            children.push(path.join(OsString::from_wide(&entry.name)));
        } else {
            totals.files += 1;
            totals.logical += entry.logical;
            totals.allocated += entry.allocated;
            ids.push((entry.id, entry.allocated));
            if entry.allocated == 0 && entry.logical >= 4096 {
                totals.zero += 1;
                if ask_zero {
                    let file = path.join(OsString::from_wide(&entry.name));
                    totals.zero_bytes += win::size_on_disk(&file).unwrap_or(0);
                }
            }
        }
    }
    children
}

/// The same with the standard library: no size on disk and no file id.
fn count_with_std(path: &Path, totals: &mut Totals) -> Result<Vec<PathBuf>, String> {
    let mut children = Vec::new();
    for entry in std::fs::read_dir(path).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let data = entry.metadata().map_err(|e| e.to_string())?;
        if data.file_type().is_symlink() {
            totals.links += 1;
        } else if data.file_attributes() & CLOUD_ONLY != 0 {
            totals.cloud += 1;
        } else if data.is_dir() {
            children.push(entry.path());
        } else {
            totals.files += 1;
            totals.logical += data.len();
        }
    }
    Ok(children)
}

fn work(shared: &Shared) -> Totals {
    let mut totals = Totals::default();
    let mut buffer = vec![0u64; 8 * 1024];
    let mut entries = Vec::new();
    let mut ids = Vec::new();
    while let Some((path, number)) = shared.next() {
        totals.folders += 1;
        entries.clear();
        ids.clear();
        let children = match shared.method {
            Method::Std => count_with_std(&path, &mut totals),
            Method::Handle => win::entries(&path, &mut buffer, &mut entries)
                .map(|()| count(&path, &entries, &mut totals, &mut ids, shared.ask_zero)),
        };
        if shared.ids != Ids::None {
            if let Ok(mut seen) = shared.seen.lock() {
                seen.take(shared.ids, number, &ids);
            }
        }
        shared.done(children.unwrap_or_else(|_| {
            totals.unreadable += 1;
            Vec::new()
        }));
    }
    totals
}

struct Options {
    method: Method,
    ids: Ids,
    ask_zero: bool,
    threads: usize,
}

fn walk(root: PathBuf, options: &Options) -> String {
    let started = Instant::now();
    let shared = Shared {
        method: options.method,
        ids: options.ids,
        ask_zero: options.ask_zero,
        queue: Mutex::new(Queue {
            waiting: vec![(root, 0)],
            ..Queue::default()
        }),
        wake: Condvar::new(),
        seen: Mutex::new(Seen::default()),
    };
    let mut totals = Totals::default();
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..options.threads)
            .map(|_| scope.spawn(|| work(&shared)))
            .collect();
        for worker in workers {
            if let Ok(part) = worker.join() {
                totals.add(&part);
            }
        }
    });
    let walked = started.elapsed().as_secs_f64();
    let mut seen = shared.seen.into_inner().unwrap_or_else(|e| e.into_inner());
    seen.settle();
    report(&totals, &seen, walked, started.elapsed().as_secs_f64())
}

fn report(totals: &Totals, seen: &Seen, walked: f64, total: f64) -> String {
    let (working_set, private) = win::peak_memory();
    format!(
        "seconds {total:.1} (walk {walked:.1}) | files {} | folders {} | unreadable {} | \
         links not followed {} | cloud only {}\n\
         logical {:.2} GiB | allocated {:.2} GiB | repeated ids {} | repeated {:.2} GiB\n\
         zero-allocation files {} | asked {:.2} GiB | repeats that disagree {}\n\
         peak working set {:.0} MiB | peak private {:.0} MiB",
        totals.files,
        totals.folders,
        totals.unreadable,
        totals.links,
        totals.cloud,
        totals.logical as f64 / GIB,
        totals.allocated as f64 / GIB,
        seen.repeated,
        seen.repeated_bytes as f64 / GIB,
        totals.zero,
        totals.zero_bytes as f64 / GIB,
        seen.disagree,
        working_set as f64 / MIB,
        private as f64 / MIB,
    )
}

/// Every entry of one folder with what both sources say, for a test folder.
fn list(folder: &Path) -> Result<String, String> {
    let mut buffer = vec![0u64; 8 * 1024];
    let mut entries = Vec::new();
    win::entries(folder, &mut buffer, &mut entries)?;
    let mut lines =
        vec!["name | logical | allocated | asked per file | attributes | tag | id".to_string()];
    for e in entries {
        let name = OsString::from_wide(&e.name);
        let asked = win::size_on_disk(&folder.join(&name));
        lines.push(format!(
            "{:.40} | {} | {} | {} | {:#x} | {:#x} | {:#018x}",
            name.to_string_lossy(),
            e.logical,
            e.allocated,
            asked.map_or("?".to_string(), |n| n.to_string()),
            e.attributes,
            e.reparse_tag,
            e.id
        ));
    }
    Ok(lines.join("\n"))
}

fn option<'a>(args: &'a [String], name: &str, otherwise: &'a str) -> &'a str {
    args.iter()
        .position(|a| a == name)
        .and_then(|at| args.get(at + 1))
        .map_or(otherwise, String::as_str)
}

pub fn run(args: &[String]) -> Result<String, String> {
    let root = PathBuf::from(args.first().ok_or("give a root folder")?);
    if args.iter().any(|a| a == "--entries") {
        return list(&root);
    }
    let method = match option(args, "--method", "handle") {
        "std" => Method::Std,
        "handle" => Method::Handle,
        other => return Err(format!("unknown method {other}")),
    };
    let ids = match option(args, "--ids", "none") {
        "none" => Ids::None,
        "set" => Ids::Set,
        "vec" => Ids::Vec,
        "records" => Ids::Records,
        other => return Err(format!("unknown ids mode {other}")),
    };
    let threads: usize = option(args, "--threads", "4")
        .parse()
        .map_err(|_| "threads must be a number")?;
    let options = Options {
        method,
        ids,
        ask_zero: args.iter().any(|a| a == "--ask-zero"),
        threads: threads.max(1),
    };
    Ok(walk(root, &options))
}
