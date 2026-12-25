//! Which bytes of a file reach what mzLab shows (`tools/byte_use.py`, `docs/agenti/byte-use.md`): `byte_use PATH JOBS OUT [--threads N] [--scans N]
//! [--reads FILE]`.
//! It opens PATH (a file, a pair or a run folder) with the readers of the app, takes a fingerprint of everything they give (index, spectra, scan headers,
//! traces, optical data, method, logs, losses), then opens it again once per job with the bytes of the job changed. A byte whose change leaves every
//! fingerprint as it was is not used. Only the first `--scans` scans of a sample are decoded (300): their records answer for the others. JOBS: one `id<TAB>member:offset+length[,member:offset+length...][<TAB>changes]` per line. OUT: `id<TAB>letters` of the parts that
//! changed (`-` none, `!` the file no longer opens). `--reads` lists the ranges the readers ask for: `member<TAB>offset<TAB>length`. The readers are the
//! published ones, untouched: a dev tool, never part of the program.
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::hash::Hasher;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::ReadAt;
use mzlab_core::json::{parse, Value};
use mzlab_core::mzml::{Chromatogram, Spectrum};
use mzlab_core::readers::{FileSet, Limits, Member, Reader};

/// The parts of an answer, in the order of their letters.
const PARTS: &str = "ISHRCUMGL";
const INDEX: usize = 0;
const SPECTRA: usize = 1;
const SCAN_HEADER: usize = 2;
const SCAN_EXTRA: usize = 3;
const TRACES: usize = 4;
const OPTICAL: usize = 5;
const METHOD: usize = 6;
const LOG_SERIES: usize = 7;
const LOSSES: usize = 8;

/// How a byte is changed: all its bits, the lowest, the highest; then to zero. The first that changes an answer settles the job.
const CHANGES: [fn(u8) -> u8; 4] = [|b| b ^ 0xFF, |b| b ^ 0x01, |b| b ^ 0x80, |_| 0];

type Print = [u64; PARTS.len()];
type Ranges = Vec<(u64, u64)>;

#[derive(Default)]
struct Fnv(u64);
impl Hasher for Fnv {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for c in bytes.chunks(8) {
            let mut w = [0u8; 8];
            w[..c.len()].copy_from_slice(c);
            self.write_u64(u64::from_le_bytes(w));
        }
    }
    fn write_u64(&mut self, x: u64) {
        self.0 = (self.0.rotate_left(23) ^ x).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        self.0 ^= self.0 >> 29;
    }
}
impl std::fmt::Write for Fnv {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        self.write(s.as_bytes());
        Ok(())
    }
}

/// The bytes of a member with the ranges of a job changed; the ranges asked for are kept when somebody wants them.
struct Changed {
    bytes: Arc<Vec<u8>>,
    ranges: Ranges,
    how: fn(u8) -> u8,
    checksum: Option<[u8; 4]>,
    asked: Option<Arc<Mutex<Ranges>>>,
}

impl ReadAt for Changed {
    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> Result<()> {
        let end = off + buf.len() as u64;
        let src = self
            .bytes
            .get(off as usize..end as usize)
            .ok_or_else(|| {
                Error::new("err.file.read")
                    .with("offset", off)
                    .with("length", buf.len())
            })?;
        buf.copy_from_slice(src);
        if let Some(a) = &self.asked {
            a.lock().unwrap().push((off, end));
        }
        let first = self.ranges.partition_point(|r| r.0 + r.1 <= off);
        for &(at, len) in self.ranges[first..].iter().take_while(|r| r.0 < end) {
            let (a, b) = (at.max(off), (at + len).min(end));
            for x in &mut buf[(a - off) as usize..(b - off) as usize] {
                *x = (self.how)(*x);
            }
        }
        for (i, x) in self.checksum.iter().flatten().enumerate() {
            let at = (CHECKSUM_AT + i) as u64;
            if (off..end).contains(&at) {
                buf[(at - off) as usize] = *x;
            }
        }
        Ok(())
    }
}

fn spectrum(h: &mut Fnv, s: &Spectrum) {
    let _ = write!(h, "{}|{}|{}", s.id, s.filter, s.profile);
    h.write_u64(u64::from(s.level));
    h.write_u64(s.polarity as u64);
    h.write_u64(s.rt.to_bits());
    h.write_u64(s.precursor.map_or(1, f64::to_bits));
    s.mz.iter().for_each(|x| h.write_u64(x.to_bits()));
    s.intensity
        .iter()
        .for_each(|x| h.write_u64(u64::from(x.to_bits())));
    s.wide
        .iter()
        .flatten()
        .for_each(|x| h.write_u64(x.to_bits()));
}

fn trace(h: &mut Fnv, t: &Result<Chromatogram>) {
    let Ok(t) = t else { return said(h, t) };
    said(h, &(&t.id, &t.kind, t.q1, t.q3, &t.unit));
    let points = t.time.iter().chain(&t.intensity);
    points.for_each(|x| h.write_u64(x.to_bits()));
}

fn said<T: std::fmt::Debug>(h: &mut Fnv, x: &T) {
    let _ = write!(h, "{}", without_hashes(&format!("{x:?}")));
}

/// The text with every SHA-1 and SHA-256 blanked: a document that lists the hash of a part it does not read says nothing of what is in it.
fn without_hashes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut run = 0;
    for c in text.chars().chain(['\0']) {
        if c.is_ascii_hexdigit() {
            run += 1;
        } else {
            if run == 40 || run == 64 {
                out.truncate(out.len() - run);
                out.push('#');
            }
            run = 0;
        }
        out.push(c);
    }
    out
}

fn sample(l: &mut dyn Reader, c: usize, scans: usize, h: &mut [Fnv]) {
    let entries = match l.index(c) {
        Ok(e) => e.to_vec(),
        Err(e) => return said(&mut h[INDEX], &e),
    };
    said(&mut h[INDEX], &entries);
    for k in 0..entries.len().min(scans) {
        match l.scan(c, k) {
            Ok(s) => {
                spectrum(&mut h[SPECTRA], &s);
                said(&mut h[SCAN_EXTRA], &l.scan_extra(c, k, &s));
            }
            Err(e) => said(&mut h[SPECTRA], &e),
        }
        match l.scan_profile(c, k) {
            Ok(Some(s)) => spectrum(&mut h[SPECTRA], &s),
            other => said(&mut h[SPECTRA], &other.map(|_| ())),
        }
        said(&mut h[SCAN_HEADER], &l.scan_header(c, k));
    }
    let traces = l.chromatograms(c);
    said(&mut h[TRACES], &traces);
    for t in traces.unwrap_or_default() {
        trace(&mut h[TRACES], &l.chromatogram(c, &t.id));
    }
    said(&mut h[OPTICAL], &l.dad_map(c));
    if let Ok(Some(_)) = l.dad_map(c) {
        said(&mut h[OPTICAL], &l.dad_spectrum(c, 0.0, 1e9));
    }
    let method = l.method(c);
    said(&mut h[METHOD], &method);
    said(&mut h[METHOD], &l.mzml_header(c));
    let doc = method.ok().and_then(|m| parse(m.as_bytes()).ok());
    let series = doc
        .as_ref()
        .and_then(|d| d.get("log_series"))
        .map(Value::arr)
        .unwrap_or_default();
    for id in series
        .iter()
        .filter_map(|s| s.get("id").and_then(Value::str))
    {
        trace(&mut h[LOG_SERIES], &l.chromatogram(c, id));
    }
    said(&mut h[LOSSES], &l.losses(c));
}

/// `None`: the file does not open.
fn print_of(set: FileSet, scans: usize) -> Option<Print> {
    let mut l = mzlab_lettori::open(set, &Limits::desktop()).ok()?;
    let mut h: [Fnv; PARTS.len()] = Default::default();
    said(&mut h[INDEX], &l.samples());
    for c in 0..l.samples().len() {
        sample(&mut *l, c, scans, &mut h);
    }
    Some(h.map(|x| x.finish()))
}

/// The start of a Thermo `.raw` and the place of the Adler-32 (seed 0) of its first 10 MiB, taken with these 4 bytes at 0.
const THERMO: &[u8] = b"\x01\xA1F\0i\0n\0n\0i\0g\0a\0n\0";
const CHECKSUM_AT: usize = 148;
const CHECKSUM_OF: usize = 10 << 20;

/// The checksum a `.raw` must carry once `ranges` are changed: without it every byte of the first 10 MiB would count as used, for the notice "changed file"
/// alone. `None` for another format, and when the job changes the checksum itself.
fn checksum(bytes: &[u8], ranges: &Ranges, how: fn(u8) -> u8) -> Option<[u8; 4]> {
    let place = CHECKSUM_AT as u64..CHECKSUM_AT as u64 + 4;
    let own = |r: &(u64, u64)| r.0 < place.end && r.0 + r.1 > place.start;
    if !bytes.starts_with(THERMO) || ranges.iter().any(own) {
        return None;
    }
    let (mut a, mut b, mut next) = (0u32, 0u32, 0usize);
    let head = &bytes[..bytes.len().min(CHECKSUM_OF)];
    // 5552 is the longest run whose sums fit in 32 bits
    for (k, block) in head.chunks(5552).enumerate() {
        for (i, &x) in block.iter().enumerate() {
            let at = (k * 5552 + i) as u64;
            while ranges.get(next).is_some_and(|r| r.0 + r.1 <= at) {
                next += 1;
            }
            let changed = ranges.get(next).is_some_and(|r| r.0 <= at);
            let x = match (place.contains(&at), changed) {
                (true, _) => 0,
                (_, true) => how(x),
                _ => x,
            };
            a += u32::from(x);
            b += a;
        }
        (a, b) = (a % 65521, b % 65521);
    }
    Some(((b << 16) | a).to_le_bytes())
}

struct Source {
    names: Vec<String>,
    bytes: Vec<Arc<Vec<u8>>>,
}

impl Source {
    fn read(path: &Path) -> std::io::Result<Source> {
        let mut found: Vec<(String, PathBuf)> = Vec::new();
        let base = path.file_name().unwrap_or_default().to_string_lossy();
        if path.is_dir() {
            let mut left = vec![path.to_path_buf()];
            while let Some(d) = left.pop() {
                for e in std::fs::read_dir(d)? {
                    let p = e?.path();
                    if p.is_dir() {
                        left.push(p);
                    } else {
                        let rel = p.strip_prefix(path).unwrap_or(&p).to_string_lossy();
                        found.push((format!("{base}/{rel}"), p.clone()));
                    }
                }
            }
            found.sort();
        } else {
            found.push((base.to_string(), path.to_path_buf()));
            for ext in ["scan", "mtd"] {
                let p = PathBuf::from(format!("{}.{ext}", path.display()));
                if p.is_file() {
                    found.push((format!("{base}.{ext}"), p));
                }
            }
        }
        let bytes = found
            .iter()
            .map(|(_, p)| std::fs::read(p).map(Arc::new))
            .collect::<std::io::Result<_>>()?;
        Ok(Source {
            names: found.into_iter().map(|f| f.0).collect(),
            bytes,
        })
    }

    fn set(
        &self,
        ranges: &BTreeMap<usize, Ranges>,
        how: fn(u8) -> u8,
        asked: Option<&[Arc<Mutex<Ranges>>]>,
    ) -> FileSet {
        let member = |(i, name): (usize, &String)| {
            let ranges = ranges.get(&i).cloned().unwrap_or_default();
            let changed = Some(&ranges).filter(|r| !r.is_empty());
            Member {
                name: name.clone(),
                dim: self.bytes[i].len() as u64,
                data: Box::new(Changed {
                    checksum: changed.and_then(|r| checksum(&self.bytes[i], r, how)),
                    bytes: self.bytes[i].clone(),
                    ranges,
                    how,
                    asked: asked.map(|a| a[i].clone()),
                }),
                // a constant: a changed byte must not count as used because the SHA-1 of the file changed
                sha1: Some("0".repeat(40)),
            }
        };
        FileSet {
            members: self.names.iter().enumerate().map(member).collect(),
        }
    }
}

struct Job {
    id: String,
    /// How many of `CHANGES` to try.
    changes: usize,
    ranges: BTreeMap<usize, Ranges>,
}

fn job(line: &str) -> Option<Job> {
    let mut columns = line.split('\t');
    let (id, list) = (columns.next()?, columns.next()?);
    let mut ranges: BTreeMap<usize, Ranges> = BTreeMap::new();
    for r in list.split(',') {
        let (m, r) = r.split_once(':')?;
        let (at, len) = r.split_once('+')?;
        ranges
            .entry(m.parse().ok()?)
            .or_default()
            .push((at.parse().ok()?, len.parse().ok()?));
    }
    ranges.values_mut().for_each(|r| r.sort_unstable());
    Some(Job {
        id: id.to_string(),
        changes: columns
            .next()
            .map_or(Some(CHANGES.len()), |n| n.parse().ok())?,
        ranges,
    })
}

fn answer(src: &Source, base: &Print, scans: usize, job: &Job) -> String {
    for how in CHANGES.into_iter().take(job.changes) {
        let set = src.set(&job.ranges, how, None);
        let got = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| print_of(set, scans)));
        let Ok(Some(p)) = got else {
            return "!".to_string();
        };
        if p != *base {
            let changed = PARTS.chars().zip(p.iter().zip(base));
            return changed
                .filter(|(_, (a, b))| a != b)
                .map(|(c, _)| c)
                .collect();
        }
    }
    "-".to_string()
}

/// Sorted, with the touching ones joined.
fn joined(mut r: Ranges) -> Ranges {
    r.sort_unstable();
    let mut out: Ranges = Vec::new();
    for (a, b) in r {
        match out.last_mut() {
            Some(l) if a <= l.1 => l.1 = l.1.max(b),
            _ => out.push((a, b)),
        }
    }
    out
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let option = |name: &str| {
        let at = args.iter().position(|a| a == name)?;
        args.get(at + 1).cloned()
    };
    let [path, jobs, out] = [0, 1, 2].map(|i| args.get(i).expect("PATH JOBS OUT"));
    let number = |name: &str, or: usize| option(name).and_then(|n| n.parse().ok()).unwrap_or(or);
    let scans = number("--scans", 300);
    let src = Source::read(Path::new(path)).expect("read the file");
    let asked: Vec<_> = src.names.iter().map(|_| Arc::default()).collect();
    let nothing = BTreeMap::new();
    let first = src.set(&nothing, CHANGES[0], Some(&asked));
    let Some(base) = print_of(first, scans) else {
        eprintln!("the file does not open");
        std::process::exit(4);
    };
    // an answer that is not the same twice (a clock, a random number) would make every byte look used
    assert_eq!(
        Some(base),
        print_of(src.set(&nothing, CHANGES[0], None), scans),
        "two reads of the same bytes differ"
    );
    if let Some(f) = option("--reads") {
        let mut text = String::new();
        for (name, a) in src.names.iter().zip(&asked) {
            for (x, y) in joined(std::mem::take(&mut *a.lock().unwrap())) {
                let _ = writeln!(text, "{name}\t{x}\t{}", y - x);
            }
        }
        std::fs::write(f, text).expect("write the reads");
    }
    let list = std::fs::read_to_string(jobs).expect("read the jobs");
    let list: Vec<Job> = list
        .lines()
        .map(|l| job(l).unwrap_or_else(|| panic!("not a job: {:.80}", l)))
        .collect();
    std::panic::set_hook(Box::new(|_| {}));
    let next = AtomicUsize::new(0);
    let answers = Mutex::new(vec![String::new(); list.len()]);
    let threads = number("--threads", 4);
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(j) = list.get(i) else { break };
                let a = answer(&src, &base, scans, j);
                answers.lock().unwrap()[i] = a;
            });
        }
    });
    let mut text = String::new();
    for (j, a) in list.iter().zip(answers.into_inner().unwrap()) {
        let _ = writeln!(text, "{}\t{a}", j.id);
    }
    std::fs::write(out, text).expect("write the answers");
}
