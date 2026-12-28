//! Reading a `.zip` that holds mass-spectrometry files (`file unzip`, the page's drop of a `.zip`; docs/agenti/zip-open.md): the central directory, the plan
//! of which entries are kept, and one entry at a time inflated into a `FileSink` with its CRC and size checked. The same code runs in the app, the CLI and the
//! page's `.wasm`, so the files written are the same bytes. Stored, deflate, Deflate64 (Windows writes it for a file over 2 GB) and XZ entries,
//! ZIP64; encrypted entries and other methods are refused.

use std::io::{self, Write};

use miniz_oxide::inflate::stream::{inflate, InflateState};
use miniz_oxide::{DataFormat, MZError, MZFlush, MZStatus};

use crate::error::{Error, Result};
use crate::idxread::ReadAt;
use crate::json::Out;
use crate::pack_read::FileSink;
use crate::runfolder::run_folder;
use crate::zip::Crc32;

mod archive;
mod bare;
mod inflate64;
mod known;
pub use known::peak_list;
mod result;
mod unxz;
pub use archive::Archive;

/// Entries a central directory may list, and its bytes: more is a damaged or hostile archive.
const MAX_ENTRIES: usize = 1_000_000;
const MAX_DIRECTORY: u64 = 512 << 20;
/// Deflate never gives more than 1032 bytes for one; with the slack of a header the declared size of an entry must stay under this.
const RATIO: u64 = 1032;
/// The same for Deflate64, whose longest match (65,538 bytes) takes 18 bits.
const RATIO_64: u64 = 29_128;
/// The same for XZ: at the best odds its longest match (273 bytes) takes a third of a bit.
const RATIO_XZ: u64 = 7_200;
/// The methods of an entry: 0 is stored.
const DEFLATE: u16 = 8;
const DEFLATE64: u16 = 9;
const XZ: u16 = 95;
/// Kept files that together inflate past `FREELY` bytes and past `DENSE` times their packed size are refused, unless the limit was typed by hand. Measured on
/// synthetic runs (raw arrays, unit m/z axis): 182 times with every intensity at zero, 30 to 70 with a few signals.
const DENSE: u64 = 250;
const FREELY: u64 = 4 << 30;
/// Input given to the inflate at a time (its output is taken `OUT` bytes at a time, so a bomb is stopped within one block).
const STEP: usize = 16 << 10;
/// Output taken from the inflate at a time.
const OUT: usize = 64 << 10;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    pub name: String,
    pub method: u16,
    pub csize: u64,
    pub size: u64,
    pub crc: u32,
    pub offset: u64,
}

fn bad(detail: &str) -> Error {
    Error::new("err.zip.bad").with("detail", detail)
}
fn le(b: &[u8], at: usize, n: usize) -> Result<u64> {
    let s = b.get(at..at + n).ok_or_else(|| bad("truncated"))?;
    Ok(s.iter().rev().fold(0u64, |a, &x| (a << 8) | x as u64))
}

/// Where the central directory is: (entries, bytes, offset), from the end record or the ZIP64 one.
fn directory(src: &mut dyn ReadAt, len: u64) -> Result<(u64, u64, u64)> {
    let tail = len.min(22 + u16::MAX as u64 + 20);
    let mut t = vec![0u8; tail as usize];
    src.read_at(len - tail, &mut t)?;
    let end = (0..t.len().saturating_sub(21))
        .rev()
        .find(|&i| t[i..i + 4] == [0x50, 0x4B, 5, 6])
        .ok_or_else(|| bad("not a zip"))?;
    let (n, size, at) = (
        le(&t, end + 10, 2)?,
        le(&t, end + 12, 4)?,
        le(&t, end + 16, 4)?,
    );
    if n != 0xFFFF && size != 0xFFFF_FFFF && at != 0xFFFF_FFFF {
        return Ok((n, size, at));
    }
    let loc = end.checked_sub(20).ok_or_else(|| bad("ZIP64 locator"))?;
    if t[loc..loc + 4] != [0x50, 0x4B, 6, 7] {
        return Err(bad("ZIP64 locator"));
    }
    let mut z = [0u8; 56];
    src.read_at(le(&t, loc + 8, 8)?, &mut z)?;
    if z[..4] != [0x50, 0x4B, 6, 6] {
        return Err(bad("ZIP64 end record"));
    }
    Ok((le(&z, 32, 8)?, le(&z, 40, 8)?, le(&z, 48, 8)?))
}

/// The entry at `p` of the directory `d` and the offset of the next one; folders come back as `None`.
fn one(d: &[u8], p: usize) -> Result<(Option<Entry>, usize)> {
    if le(d, p, 4)? != 0x0201_4B50 {
        return Err(bad("central directory"));
    }
    let (flags, method) = (le(d, p + 8, 2)?, le(d, p + 10, 2)? as u16);
    let (crc, mut csize, mut size, mut off) = (
        le(d, p + 16, 4)?,
        le(d, p + 20, 4)?,
        le(d, p + 24, 4)?,
        le(d, p + 42, 4)?,
    );
    let (nl, el, cl) = (
        le(d, p + 28, 2)? as usize,
        le(d, p + 30, 2)? as usize,
        le(d, p + 32, 2)? as usize,
    );
    let raw = d.get(p + 46..p + 46 + nl).ok_or_else(|| bad("truncated"))?;
    // ZIP64 extra field: the values that read 0xFFFFFFFF, in the order size, packed size, offset
    let ex = d
        .get(p + 46 + nl..p + 46 + nl + el)
        .ok_or_else(|| bad("truncated"))?;
    let mut q = 0;
    while q + 4 <= ex.len() {
        let (id, l) = (le(ex, q, 2)?, le(ex, q + 2, 2)? as usize);
        if id == 1 {
            let mut k = q + 4;
            for v in [&mut size, &mut csize, &mut off] {
                if *v == 0xFFFF_FFFF {
                    *v = le(ex, k, 8)?;
                    k += 8;
                }
            }
        }
        q += 4 + l;
    }
    let next = p + 46 + nl + el + cl;
    if flags & 1 != 0 {
        return Err(Error::new("err.zip.unsupported").with("detail", "encrypted"));
    }
    let deflate64 = cfg!(feature = "deflate64") && method == DEFLATE64;
    let xz = cfg!(feature = "zip-xz") && method == XZ;
    if !matches!(method, 0 | DEFLATE) && !deflate64 && !xz {
        return Err(Error::new("err.zip.unsupported").with("detail", format!("method {method}")));
    }
    let name = String::from_utf8_lossy(raw).replace('\\', "/");
    if !safe(&name) {
        return Err(Error::new("err.zip.unsafe").with("name", name));
    }
    if name.ends_with('/') {
        return Ok((None, next));
    }
    let impossible = match method {
        0 => size != csize,
        DEFLATE64 => size > csize.saturating_mul(RATIO_64) + (1 << 16),
        XZ => size > csize.saturating_mul(RATIO_XZ),
        _ => size > csize.saturating_mul(RATIO) + 1024,
    };
    if impossible {
        return Err(Error::new("err.zip.bomb").with("name", name));
    }
    Ok((
        Some(Entry {
            name,
            method,
            csize,
            size,
            crc: crc as u32,
            offset: off,
        }),
        next,
    ))
}

/// The entries of the archive (folders left out), in the order of the central directory. `len` is the size of the archive.
pub fn list(src: &mut dyn ReadAt, len: u64) -> Result<Vec<Entry>> {
    let (n, size, at) = directory(src, len)?;
    if n as usize > MAX_ENTRIES
        || size > MAX_DIRECTORY
        || at.checked_add(size).is_none_or(|e| e > len)
    {
        return Err(bad("central directory"));
    }
    let mut d = vec![0u8; size as usize];
    src.read_at(at, &mut d)?;
    let (mut p, mut out) = (0usize, Vec::new());
    for _ in 0..n {
        let (e, next) = one(&d, p)?;
        out.extend(e);
        p = next;
    }
    // entries that share bytes (a "quine" zip) would be read many times over
    let mut spans: Vec<(u64, u64)> = out
        .iter()
        .map(|e| (e.offset, e.offset.saturating_add(30 + e.csize)))
        .collect();
    crate::sortc::slice_ord(&mut spans);
    if spans.windows(2).any(|w| w[1].0 < w[0].1) {
        return Err(bad("entries overlap"));
    }
    Ok(out)
}

/// A `.zip` under the name of a run (`S1.raw`, `S1.d`, `S1.wiff`), as some public archives and mail programs leave it: `start` gives the first bytes of the file, asked only for such a name. The page
/// has the same rule (`openFormats` of `upload-helpers.js`). Formats that are archives themselves (`.dx`, `.mzpeak`) are not in it.
pub fn named_as_run(name: &str, start: impl FnOnce() -> Vec<u8>) -> bool {
    let end = name.rsplit('.').next().unwrap_or("");
    let run = ["raw", "d", "wiff"];
    run.iter().any(|e| end.eq_ignore_ascii_case(e)) && start().starts_with(b"PK\x03\x04")
}

/// A name that stays inside the folder it is written to.
fn safe(n: &str) -> bool {
    !n.is_empty()
        && !n.starts_with('/')
        && !n.contains('\0')
        && !n.split('/').any(|c| c == ".." || c.contains(':'))
}

/// An entry kept: a file the readers open, any file inside a `.d` or `.raw` folder (kept together), the files of a run whose folder has another name
/// (`runfolder.rs`), or a spectrum of a Bruker flex sample with its parameters.
/// Mac resource forks are never kept.
pub fn known(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    let c: Vec<&str> = l.split('/').collect();
    if c.contains(&"__macosx") || c.last().is_some_and(|f| f.starts_with("._")) {
        return false;
    }
    let (last, dirs) = c.split_last().unwrap_or((&"", &[]));
    dirs.iter()
        .any(|d| d.ends_with(".d") || d.ends_with(".raw"))
        || known::KNOWN.iter().any(|k| last.ends_with(k))
        || run_folder(&c).is_some()
        || (matches!(*last, "fid" | "acqus" | "acqu") && flex_sample(name).is_some())
}

/// Where in the path the folder of a Bruker flex sample is.
fn flex_sample(path: &str) -> Option<usize> {
    let c: Vec<&str> = path.split('/').collect();
    crate::flexname::sample_len(&c).map(|n| n - 1)
}

/// The name the page and the app show for a kept entry: a file inside a `.d`, `.raw` or flex sample folder keeps its path from that folder (`S1.d/AcqData/MSScan.bin`, as
/// `webkitRelativePath` of a picked folder), and so do the files of a run in a folder of any name (`runfolder.rs`); any other file is its own name, whatever folders the archive put it in.
pub fn display_name(path: &str) -> String {
    let c: Vec<&str> = path.split('/').collect();
    let at = c[..c.len() - 1].iter().position(|d| {
        let l = d.to_ascii_lowercase();
        l.ends_with(".d") || l.ends_with(".raw")
    });
    let l: Vec<String> = c.iter().map(|p| p.to_ascii_lowercase()).collect();
    let l: Vec<&str> = l.iter().map(String::as_str).collect();
    let at = at.or_else(|| flex_sample(path)).or_else(|| run_folder(&l));
    c[at.unwrap_or(c.len() - 1)..].join("/")
}

/// What a drop of this archive would write: the kept entries (indexes into the list), their inflated bytes, and the entries left out.
#[derive(Debug, PartialEq)]
pub struct Plan {
    pub keep: Vec<usize>,
    pub bytes: u64,
    pub ignored: usize,
}

/// The most the kept files may inflate to (`err.zip.tooBig` beyond).
#[derive(Clone, Copy, Debug)]
pub enum Limit {
    /// The program's own limit: an archive far denser than measurement files is refused too (`err.zip.dense`).
    Usual(u64),
    /// Typed by the user: the only limit.
    Asked(u64),
}

/// True for `bytes` inflated from `packed` that no measurement file reaches.
pub fn too_dense(packed: u64, bytes: u64) -> bool {
    bytes > FREELY && bytes > packed.saturating_mul(DENSE)
}

/// `len`: the size of the archive, which the packed sizes cannot pass. An archive with no known file is `err.zip.noKnown` with its first names.
pub fn plan(entries: &[Entry], len: u64, limit: Limit) -> Result<Plan> {
    let that = |of: &dyn Fn(&str) -> bool| -> Vec<usize> {
        (0..entries.len())
            .filter(|&i| of(&entries[i].name))
            .collect()
    };
    // the peak lists of a run stay beside it: they are the measurement only when the archive holds no run
    let mut keep = that(&known);
    if keep.is_empty() {
        keep = that(&peak_list);
    }
    if keep.is_empty() {
        let first: Vec<&str> = entries.iter().take(3).map(|e| e.name.as_str()).collect();
        return Err(Error::new("err.zip.noKnown")
            .with("names", first.join(", "))
            .with("count", entries.len()));
    }
    // two files that would carry one name (`a/run.mzML` and `b/run.mzML`) cannot both be opened: the archive is refused, not one of them picked
    let mut names: Vec<String> = keep
        .iter()
        .map(|&i| display_name(&entries[i].name).to_ascii_lowercase())
        .collect();
    crate::sortc::slice_ord(&mut names);
    if let Some(w) = names.windows(2).find(|w| w[0] == w[1]) {
        return Err(Error::new("err.zip.duplicate").with("name", &w[0]));
    }
    let bytes = keep
        .iter()
        .fold(0u64, |a, &i| a.saturating_add(entries[i].size));
    let (Limit::Usual(max_bytes) | Limit::Asked(max_bytes)) = limit;
    if bytes > max_bytes {
        return Err(Error::new("err.zip.tooBig")
            .with("need", bytes)
            .with("limit", max_bytes));
    }
    let packed = keep
        .iter()
        .fold(0u64, |a, &i| a.saturating_add(entries[i].csize))
        .min(len);
    if matches!(limit, Limit::Usual(_)) && too_dense(packed, bytes) {
        return Err(Error::new("err.zip.dense")
            .with("need", bytes)
            .with("packed", packed));
    }
    Ok(Plan {
        ignored: entries.len() - keep.len(),
        keep,
        bytes,
    })
}

/// Writes into the sink while counting, checking the CRC and refusing more than the entry declared (a bomb is stopped at the first byte over).
struct Fwd<'a> {
    sink: &'a mut dyn FileSink,
    n: u64,
    max: u64,
    crc: Crc32,
    err: Option<Error>,
}

impl Write for Fwd<'_> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        if self.n + b.len() as u64 > self.max {
            return Err(io::Error::other("bomb"));
        }
        if let Err(e) = self.sink.write(b) {
            self.err = Some(e);
            return Err(io::Error::other("sink"));
        }
        self.crc.update(b);
        self.n += b.len() as u64;
        Ok(b.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Inflates `e` into `sink` under `path`: kept (`end(true)`) only when the size and the CRC-32 are the ones the directory names.
pub fn extract(
    src: &mut dyn ReadAt,
    len: u64,
    e: &Entry,
    path: &str,
    sink: &mut dyn FileSink,
) -> Result<()> {
    sink.begin(path)?;
    match run(src, len, e, sink) {
        Ok(()) => sink.end(true),
        Err(x) => {
            let _ = sink.end(false);
            Err(x)
        }
    }
}

/// Where the data of `e` starts, from its local header (the lengths of its name and extra field may differ from the directory's).
fn data_start(src: &mut dyn ReadAt, len: u64, e: &Entry) -> Result<u64> {
    let mut h = [0u8; 30];
    if e.offset.checked_add(30).is_none_or(|x| x > len) {
        return Err(bad("truncated"));
    }
    src.read_at(e.offset, &mut h)?;
    if le(&h, 0, 4)? != 0x0403_4B50 {
        return Err(bad("local header"));
    }
    let start = e.offset + 30 + le(&h, 26, 2)? + le(&h, 28, 2)?;
    if start.checked_add(e.csize).is_none_or(|x| x > len) {
        return Err(bad("truncated"));
    }
    Ok(start)
}

fn run(src: &mut dyn ReadAt, len: u64, e: &Entry, sink: &mut dyn FileSink) -> Result<()> {
    if let Some(done) = result::copy(src, len, e, sink) {
        return done;
    }
    let start = data_start(src, len, e)?;
    let name = e.name.clone();
    let mut f = Fwd {
        sink,
        n: 0,
        max: e.size,
        crc: Crc32::new(),
        err: None,
    };
    let (mut at, mut buf) = (0u64, vec![0u8; STEP]);
    let mut fail: Option<io::Error> = None;
    let mut ended = e.method != DEFLATE;
    if cfg!(feature = "deflate64") && e.method == DEFLATE64 {
        fail = inflate64::entry(src, start, e.csize, &mut f).err();
        at = e.csize;
    }
    if cfg!(feature = "zip-xz") && e.method == XZ {
        fail = unxz::entry(src, start, (e.csize, e.size), &mut f).err();
        at = e.csize;
    }
    let mut st = InflateState::new_boxed(DataFormat::Raw);
    let mut o = vec![0u8; OUT];
    'read: while at < e.csize && fail.is_none() {
        let k = (e.csize - at).min(STEP as u64) as usize;
        src.read_at(start + at, &mut buf[..k])?;
        at += k as u64;
        if e.method == 0 {
            fail = f.write_all(&buf[..k]).err();
            continue;
        }
        let mut input = &buf[..k];
        // a piece of input may inflate to many output blocks; the bytes of every block are checked against the declared size as they come
        loop {
            let r = inflate(&mut st, input, &mut o, MZFlush::None);
            input = &input[r.bytes_consumed..];
            if let Err(x) = f.write_all(&o[..r.bytes_written]) {
                fail = Some(x);
                break 'read;
            }
            match r.status {
                Ok(MZStatus::StreamEnd) => {
                    ended = true;
                    break 'read;
                }
                Ok(_) | Err(MZError::Buf)
                    if (r.bytes_consumed > 0 || r.bytes_written > 0)
                        && (!input.is_empty() || r.bytes_written == o.len()) => {}
                Ok(_) | Err(MZError::Buf) => break,
                Err(x) => {
                    fail = Some(io::Error::other(format!("{x:?}")));
                    break 'read;
                }
            }
        }
    }
    if fail.is_none() && !ended {
        fail = Some(io::Error::other("the data ends before the stream does"));
    }
    if let Some(x) = f.err.take() {
        return Err(x);
    }
    if let Some(x) = fail {
        return Err(if x.to_string() == "bomb" {
            Error::new("err.zip.bomb").with("name", name)
        } else if x.kind() == io::ErrorKind::Unsupported {
            Error::new("err.zip.unsupported").with("detail", x)
        } else {
            Error::new("err.zip.bad").with("detail", format!("{name}: {x}"))
        });
    }
    if f.n != e.size {
        return Err(bad(&format!("{name}: size differs from the directory")));
    }
    if f.crc.value() != e.crc {
        return Err(Error::new("err.zip.crc").with("name", name));
    }
    Ok(())
}

/// The whole job of `file unzip` and of the page: list, plan, refuse existing files without `force` (`err.pack.exists`, nothing written), ask the sink for the
/// room, then write the kept entries one by one. `archive` is the name of the file: it names the folder of an archive that holds only its content (`bare.rs`). With `dry_run` nothing is written. Returns the entries and the plan for `run_json`.
pub fn unzip(
    src: &mut dyn ReadAt,
    len: u64,
    archive: &str,
    sink: &mut dyn FileSink,
    limit: Limit,
    force: bool,
    dry_run: bool,
) -> Result<(Vec<Entry>, Plan)> {
    let mut entries = list(src, len)?;
    match result::whole(&entries, archive, len) {
        Some(run) => entries = vec![run],
        None => bare::mend(&mut entries, archive),
    }
    let p = plan(&entries, len, limit)?;
    // a file replaced with `force` gives its room back, so only the new ones are asked for
    let (mut there, mut need) = (Vec::new(), 0u64);
    for &i in &p.keep {
        if sink.exists(&entries[i].name)? {
            there.push(entries[i].name.as_str());
        } else {
            need = need.saturating_add(entries[i].size);
        }
    }
    if let Some(first) = there.first().filter(|_| !force) {
        return Err(Error::new("err.pack.exists")
            .with("path", first)
            .with("count", there.len()));
    }
    sink.room(need)?;
    if !dry_run {
        for &i in &p.keep {
            extract(src, len, &entries[i], &entries[i].name, sink)?;
        }
    }
    Ok((entries, p))
}

/// `unzip-run/1`: what was (or, with `dry_run`, would be) written, with the sizes, and how many entries were left out. The CLI and the page print these bytes.
pub fn run_json(entries: &[Entry], p: &Plan, dry_run: bool) -> String {
    let mut o = Out(String::new());
    o.raw("{\"schema\":\"unzip-run/1\",\"ok\":true,\"dry_run\":")
        .raw(if dry_run { "true" } else { "false" })
        .raw(",\"files\":[");
    for (i, &k) in p.keep.iter().enumerate() {
        o.raw(if i > 0 { ",{\"path\":" } else { "{\"path\":" })
            .str(&entries[k].name)
            .raw(",\"name\":")
            .str(&display_name(&entries[k].name))
            .raw(",\"size\":")
            .int(entries[k].size as i64)
            .raw("}");
    }
    o.raw("],\"bytes\":")
        .int(p.bytes as i64)
        .raw(",\"ignored\":")
        .int(p.ignored as i64)
        .raw("}\n");
    o.0
}

#[cfg(test)]
mod tests;
