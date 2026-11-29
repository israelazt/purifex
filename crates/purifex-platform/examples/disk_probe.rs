//! Research probe for task 1.1 of `docs/DISK_CLEANER_PLAN.md`: how to walk a disk.
//! Read-only. It prints totals and timings, never names, except with `--entries`,
//! which is meant for a hand-made test folder.
//!
//! `cargo run --release -p purifex-platform --example disk_probe -- <root>
//!  [--method std|handle] [--threads N] [--ids none|set|vec|records] [--ask-zero]`
//! `... -- <folder> --entries`

#[cfg(windows)]
#[path = "disk_probe/win.rs"]
mod win;

#[cfg(windows)]
#[path = "disk_probe/walk.rs"]
mod walk;

#[cfg(windows)]
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match walk::run(&args) {
        Ok(report) => println!("{report}"),
        Err(why) => eprintln!("{why}"),
    }
}

#[cfg(not(windows))]
fn main() {
    println!("disk_probe needs Windows");
}
