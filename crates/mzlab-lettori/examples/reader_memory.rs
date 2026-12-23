//! Memory of the index of a maker's file, native: heap peak (counting allocator) of the opening of the reader and of the build of the `.mzidx`, and per scan. It gives
//! the figures of `mzlab_core::estimate::reader_index_bytes` (docs/agenti/memory.md). Pointers of 64 bits: in a .wasm the strings and the lists weigh less.
//! `cargo run --release --example reader_memory -p mzlab-lettori -- FILE_OR_FOLDER... [--budget MB]`; several files are the members of one dataset.
use std::alloc::{GlobalAlloc, Layout, System};
use std::fs::{File, OpenOptions};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

use mzlab_core::readers::{FileSet, Limits, Member};
use mzlab_core::{estimate, mzidx, upload};

struct Tally;
static ALIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
// SAFETY: forwards every call to the system allocator and only counts the bytes.
unsafe impl GlobalAlloc for Tally {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        unsafe {
            let v = ALIVE.fetch_add(l.size(), Ordering::Relaxed) + l.size();
            PEAK.fetch_max(v, Ordering::Relaxed);
            System.alloc(l)
        }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe {
            ALIVE.fetch_sub(l.size(), Ordering::Relaxed);
            System.dealloc(p, l)
        }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        unsafe {
            let v = (ALIVE.fetch_add(n, Ordering::Relaxed) + n).saturating_sub(l.size());
            ALIVE.fetch_sub(l.size(), Ordering::Relaxed);
            PEAK.fetch_max(v, Ordering::Relaxed);
            System.realloc(p, l, n)
        }
    }
}
#[global_allocator]
static A: Tally = Tally;

/// Heap peak in MB since the last call.
fn peak() -> f64 {
    PEAK.swap(ALIVE.load(Ordering::Relaxed), Ordering::Relaxed) as f64 / 1_048_576.0
}

fn alive() -> f64 {
    ALIVE.load(Ordering::Relaxed) as f64 / 1_048_576.0
}

/// The index is written nowhere: only the heap is measured.
struct Sink;
impl mzidx::Output for Sink {
    fn write_at(&mut self, _o: u64, _d: &[u8]) -> mzlab_core::Result<()> {
        Ok(())
    }
}

fn members(path: &Path, name: String, out: &mut Vec<Member>) {
    if path.is_dir() {
        let mut inside: Vec<_> = std::fs::read_dir(path).unwrap().flatten().collect();
        inside.sort_by_key(std::fs::DirEntry::file_name);
        for e in inside {
            members(
                &e.path(),
                format!("{name}/{}", e.file_name().to_string_lossy()),
                out,
            );
        }
        return;
    }
    let f = File::open(path).unwrap();
    out.push(Member {
        name,
        dim: f.metadata().unwrap().len(),
        data: Box::new(f),
        sha1: Some(String::new()),
    });
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let at = a.iter().position(|x| x == "--budget").unwrap_or(a.len());
    let budget: usize = a.get(at + 1).and_then(|s| s.parse().ok()).unwrap_or(256);
    let mut fs = FileSet { members: vec![] };
    for p in &a[..at] {
        let p = Path::new(p);
        let name = p.file_name().unwrap().to_string_lossy().into_owned();
        members(p, name, &mut fs.members);
    }
    let _ = peak();
    let mut l = mzlab_lettori::open(fs, &Limits::desktop()).expect("open");
    let n = l.index_without_tic(0).expect("index").len();
    let per = |mb: f64| mb * 1_048_576.0 / n.max(1) as f64;
    let kept = alive();
    println!(
        "open   peak {:>7.1} MB, kept {kept:>7.1} MB ({:.0} B per scan), {n} scans",
        peak(),
        per(kept)
    );
    let spool = std::env::temp_dir().join(format!("reader_memory-{}", std::process::id()));
    let mut sp = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(&spool)
        .expect("scratch file");
    let r = upload::index_reader_with(
        &mut *l,
        0,
        &mut || Ok(vec![]),
        "x",
        &mut Sink,
        budget << 20,
        Some(&mut sp as &mut dyn mzlab_core::mzidx_spill::Spill),
        None,
        &mut |_| println!("table  peak {:>7.1} MB, alive {:.1} MB", peak(), alive()),
    );
    let _ = std::fs::remove_file(&spool);
    r.expect("index");
    let top = peak();
    println!(
        "index  peak {top:>7.1} MB, {:.0} B per scan above the reader and half of the budget; estimate {:.0} MB",
        per((top - kept - budget as f64 / 2.0).max(0.0)),
        estimate::reader_index_bytes(n, budget << 20, 1) as f64 / 1_048_576.0
    );
}
