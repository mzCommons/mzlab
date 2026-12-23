//! `.mzidx` builder (format: docs/agenti/mzidx.md): the peaks of an mzML or `.raw` stream or of a `Lettore`, sorted by m/z, written to any `Output`.
//! The result is byte for byte what `mzlab/reader/mzidx.py::build` writes. The scan table (JSON rows), the source and run
//! descriptions and the per-scan level, polarity, RT and TIC come from the caller (`ScanTable`): in the browser from the
//! Python reader, which has already read the headers; this crate only decodes the peaks.
//! Memory is bounded by `budget` bytes of peaks: if all of them fit they are kept from the first pass; otherwise a first pass
//! counts the peaks of every 1-unit m/z bucket and the buckets are written in rounds, each one decoding the stream again.

use std::cmp::Ordering;
use std::io::{Cursor, Seek, SeekFrom, Write};

use crate::error::{Error, Result};
use crate::mzidx_order::sort_buckets;
use crate::mzidx_spill::{align, read_parts, Parts, Spill};
use crate::mzml::Spectrum;
mod crc;
mod late;
mod streamed;
pub use late::{build_mzml_corriere, build_mzml_late};
pub use streamed::build_mzml_streamed;

pub const BLOCK: u64 = 16384;
const ALIGN: u64 = 64;
const HEADER: usize = 64;
pub(crate) const NB: usize = 10000;
/// Bytes the build holds per scan for its membership list (`member`): the vector header and the small allocation behind it.
const MEMBER_BYTES: usize = 104;
/// Default bytes of peaks held in memory (the browser budget is 192 MB at the least).
pub const DEFAULT_BUDGET: usize = 64 << 20;

/// Where the file goes: writes at absolute offsets (gaps read as zeros). Files, `Cursor<Vec<u8>>` and the browser's callback implement it.
pub trait Output {
    fn write_at(&mut self, offset: u64, data: &[u8]) -> Result<()>;
}

fn io_error(e: std::io::Error) -> Error {
    Error::new("err.file.index").with("detail", e)
}

impl<W: Write + Seek> Output for W {
    fn write_at(&mut self, offset: u64, data: &[u8]) -> Result<()> {
        self.seek(SeekFrom::Start(offset)).map_err(io_error)?;
        self.write_all(data).map_err(io_error)
    }
}

/// What the caller knows about the scans before the peaks are read.
#[derive(Debug, Clone, Default)]
pub struct ScanTable {
    pub level: Vec<u8>,
    /// +1, -1 or 0.
    pub polarity: Vec<i8>,
    pub rt: Vec<f64>,
    pub tic: Vec<f64>,
    /// The rows of `SCAN_COLUMNS` as compact JSON, written as they are.
    pub scans_json: Vec<u8>,
    /// JSON objects for `source` and `run` of the metadata, written as they are.
    pub source_json: String,
    pub run_json: String,
    /// MS1 peaks as `f32` (high-resolution file).
    pub hr1: bool,
    /// Spectra the mzML declares in `<spectrumList count>` (0 when unknown or not an mzML): more than `level.len()` means the file is truncated.
    pub declared: usize,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stats {
    pub scans: usize,
    pub peaks: u64,
    pub sections: usize,
    /// Times the stream was decoded.
    pub passes: usize,
    pub bytes: u64,
    /// Spectra the file declares beyond the ones it holds (a truncated mzML; 0 when the count is not known).
    pub missing: usize,
    /// Spectra and chromatograms of an mzML whose own data did not decode (`Losses::damaged`): kept as rows with no points or with the finite points.
    pub damaged: usize,
    /// Chromatograms of an mzML whose own data did not decode.
    pub damaged_traces: usize,
    pub rewidth: usize, // spectra read at the width their bytes prove (`Losses::rewidth`)
}

pub(crate) trait Num: Copy + Default + Send {
    const SIZE: usize;
    /// Values rounded to 32 bits (the buckets are those of the rounded value).
    const F32: bool;
    fn from64(x: f64) -> Self;
    fn to64(self) -> f64;
    /// The little-endian bytes into `out`, which is `SIZE` long.
    fn le(self, out: &mut [u8]);
}
fn get0<T: Copy + Default>(v: &[T], i: usize) -> T {
    v.get(i).copied().unwrap_or_default()
}

impl Num for f32 {
    const SIZE: usize = 4;
    const F32: bool = true;
    #[allow(clippy::cast_possible_truncation)] // f32 is the stored width of the profile arrays
    fn from64(x: f64) -> Self {
        x as f32
    }
    fn to64(self) -> f64 {
        self as f64
    }
    fn le(self, out: &mut [u8]) {
        out.copy_from_slice(&self.to_le_bytes());
    }
}
impl Num for f64 {
    const SIZE: usize = 8;
    const F32: bool = false;
    fn from64(x: f64) -> Self {
        x
    }
    fn to64(self) -> f64 {
        self
    }
    fn le(self, out: &mut [u8]) {
        out.copy_from_slice(&self.to_le_bytes());
    }
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Peak<T> {
    pub(crate) mz: T,
    pub(crate) it: T,
    pub(crate) pos: u32,
}

/// Ascending, NaN last (as `np.argsort`).
pub(crate) fn by_mz<T: Num>(a: &Peak<T>, b: &Peak<T>) -> Ordering {
    let (x, y) = (a.mz.to64(), b.mz.to64());
    match (x.is_nan(), y.is_nan()) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
        _ => x.partial_cmp(&y).unwrap_or(Ordering::Equal),
    }
}

/// `floor(x)` clamped to `0..NB` (NaN in the last): for `x > 0` the cast truncates, which is the floor.
#[inline]
#[allow(clippy::cast_possible_truncation)] // `x` is in 0..NB here
pub(crate) fn bucket(x: f64) -> usize {
    if x.is_nan() || x >= (NB - 1) as f64 {
        NB - 1
    } else if x <= 0.0 {
        0
    } else {
        x as usize
    }
}

fn reserve<T>(v: &mut Vec<T>, extra: usize) -> Result<()> {
    v.try_reserve(extra).map_err(|_| Error::memory_budget())
}

/// The sums and base peaks of a section, taken from its peaks in table order.
struct Totals {
    acc: Vec<f64>,
    bpm: Vec<f64>,
    bpy: Vec<f64>,
    have: Vec<bool>,
}

impl Totals {
    fn new(n: usize) -> Self {
        Totals {
            acc: vec![0.0; n],
            bpm: vec![0.0; n],
            bpy: vec![0.0; n],
            have: vec![false; n],
        }
    }
    fn add(&mut self, pos: usize, mz: f64, it: f64) {
        if let Some(a) = self.acc.get_mut(pos) {
            *a += it;
        }
        if let (Some(have), Some(bpy), Some(bpm)) = (
            self.have.get_mut(pos),
            self.bpy.get_mut(pos),
            self.bpm.get_mut(pos),
        ) && (!*have || it >= *bpy)
        {
            *bpm = mz;
            *bpy = it;
            *have = true;
        }
    }
}

trait Sect {
    /// Adds what pass 1 counted for a group of scans of this section.
    fn assorbi(&mut self, g: &Group);
    /// Takes the kept peaks of the groups of this section (`rank`: the number of each scan of the file in this section) into the buckets of a round
    /// that spans all of them, ready for `flush`.
    fn load(&mut self, da: &[&Group], rank: &[u32]) -> Result<()>;
    fn n_peaks(&self) -> u64;
    /// Bytes per peak while a round holds it.
    fn cost(&self, b: usize) -> usize;
    fn begin_round(&mut self, lo: usize, hi: usize) -> Result<()>;
    /// The round is filled from the scratch file: its partitions come one after the other, so a peak whose bucket changed by the 32-bit rounding can
    /// come before the peaks of earlier scans; equal m/z are then ordered by scan, as a round filled in scan order has them.
    fn per_scan(&mut self);
    fn fill(&mut self, sp: &Spectrum, pos: u32) -> Result<()>;
    /// The same for one peak (a peak read back from the scratch file).
    fn fill_pk(&mut self, mz: f64, it: f64, pos: u32) -> Result<()>;
    /// Sorts what the section holds (the round `[lo, hi)`) and writes it.
    fn flush(&mut self, out: &mut dyn Output, off: &Offsets) -> Result<()>;
    fn finish(&mut self, out: &mut dyn Output, off: &Offsets) -> Result<()>;
}

#[derive(Clone, Default)]
struct Offsets {
    rt: u64,
    tic: u64,
    scan_ids: u64,
    sumint: u64,
    bp_mz: u64,
    bp_inten: u64,
    fence: u64,
    mz: u64,
    inten: u64,
    pos: u64,
}

struct Sec<T: Num> {
    counts: Vec<u32>,
    before: Vec<u64>,
    n: u64,
    /// Equal m/z are ordered by scan: the round holds peaks of more than one group (`carica`) or comes from the scratch file (`per_scansione`).
    per_scansione: bool,
    // round state
    lo: usize,
    hi: usize,
    round: Vec<Peak<T>>,
    cursor: Vec<usize>,
    base: Vec<usize>,
    done: u64,
    totals: Totals,
    fence: Vec<T>,
    bytes: Vec<u8>,
}

impl<T: Num> Sec<T> {
    fn new(n_scans: usize) -> Self {
        Sec {
            counts: vec![0; NB],
            before: Vec::new(),
            n: 0,
            per_scansione: false,
            lo: 0,
            hi: 0,
            round: Vec::new(),
            cursor: vec![0; NB],
            base: vec![0; NB],
            done: 0,
            totals: Totals::new(n_scans),
            fence: Vec::new(),
            bytes: Vec::new(),
        }
    }

    /// Writes `peaks` (sorted, following the ones already written) and updates the sums, base peaks and fence values; one column at a time into fixed-width cells (no length check or `match` per value: this loop was the biggest cost of the rounds on the site).
    fn emit(&mut self, out: &mut dyn Output, off: &Offsets, peaks: &[Peak<T>]) -> Result<()> {
        const CHUNK: usize = 1 << 16;
        let mut g = (BLOCK - self.done % BLOCK) % BLOCK;
        while let Some(p) = usize::try_from(g).ok().and_then(|i| peaks.get(i)) {
            self.fence.push(p.mz);
            g += BLOCK;
        }
        for chunk in peaks.chunks(CHUNK) {
            let (need, at) = (chunk.len() * T::SIZE, self.done);
            let more = need.saturating_sub(self.bytes.len());
            reserve(&mut self.bytes, more)?;
            self.bytes.resize(self.bytes.len().max(need), 0);
            let b = self.bytes.get_mut(..need).unwrap_or_default();
            for (c, p) in b.chunks_exact_mut(T::SIZE).zip(chunk) {
                p.mz.le(c);
            }
            out.write_at(off.mz + at * T::SIZE as u64, b)?;
            for (c, p) in b.chunks_exact_mut(T::SIZE).zip(chunk) {
                p.it.le(c);
            }
            out.write_at(off.inten + at * T::SIZE as u64, b)?;
            let b = self.bytes.get_mut(..chunk.len() * 4).unwrap_or_default();
            for (c, p) in b.chunks_exact_mut(4).zip(chunk) {
                c.copy_from_slice(&(p.pos as i32).to_le_bytes());
                self.totals.add(p.pos as usize, p.mz.to64(), p.it.to64());
            }
            out.write_at(off.pos + at * 4, b)?;
            self.done += chunk.len() as u64;
        }
        Ok(())
    }
}

impl<T: Num> Sect for Sec<T> {
    fn assorbi(&mut self, g: &Group) {
        let counts = if T::F32 { &g.counts32 } else { &g.counts };
        for (c, x) in self.counts.iter_mut().zip(counts) {
            *c += x;
        }
        self.n += g.n;
    }

    #[allow(clippy::indexing_slicing, clippy::cast_possible_truncation)] // the indexes come from the table, checked against `n_scans`
    fn load(&mut self, da: &[&Group], rank: &[u32]) -> Result<()> {
        self.begin_round(0, NB)?;
        for g in da {
            // a group keeps one of the two (`Gruppo::f32`); `f32 -> f64 -> f32` gives back the same bits
            let p64 = g.kept.iter().map(|p| (p.mz, p.it, p.pos));
            let p32 = g.kept32.iter().map(|p| (p.mz.to64(), p.it.to64(), p.pos));
            for (mz, it, pos) in p64.chain(p32) {
                let q = Peak {
                    mz: T::from64(mz),
                    it: T::from64(it),
                    pos: rank[pos as usize],
                };
                let b = bucket(q.mz.to64());
                self.round[self.cursor[b]] = q;
                self.cursor[b] += 1;
            }
        }
        self.per_scansione = da.len() > 1;
        Ok(())
    }

    fn n_peaks(&self) -> u64 {
        self.n
    }

    fn cost(&self, b: usize) -> usize {
        get0(&self.counts, b) as usize * std::mem::size_of::<Peak<T>>()
    }

    fn begin_round(&mut self, lo: usize, hi: usize) -> Result<()> {
        if self.before.is_empty() {
            self.before = self
                .counts
                .iter()
                .scan(0u64, |a, &c| Some(std::mem::replace(a, *a + c as u64)))
                .collect();
        }
        self.lo = lo;
        self.hi = hi;
        let mut at = 0usize;
        for b in lo..hi {
            if let (Some(base), Some(cursor)) = (self.base.get_mut(b), self.cursor.get_mut(b)) {
                (*base, *cursor) = (at, at);
            }
            at += get0(&self.counts, b) as usize;
        }
        self.round = Vec::new();
        reserve(&mut self.round, at)?;
        self.round.resize(at, Peak::default());
        self.done = get0(&self.before, lo);
        Ok(())
    }

    fn per_scan(&mut self) {
        self.per_scansione = true;
    }

    fn fill(&mut self, sp: &Spectrum, pos: u32) -> Result<()> {
        for (j, &mz) in sp.mz.iter().enumerate() {
            self.fill_pk(mz, sp.intensity_f64(j), pos)?;
        }
        Ok(())
    }

    #[inline]
    fn fill_pk(&mut self, mz: f64, it: f64, pos: u32) -> Result<()> {
        let p = Peak {
            mz: T::from64(mz),
            it: T::from64(it),
            pos,
        };
        let b = bucket(p.mz.to64());
        if b >= self.lo
            && b < self.hi
            && let Some(c) = self.cursor.get_mut(b)
        {
            if let Some(slot) = self.round.get_mut(*c) {
                *slot = p;
            }
            *c += 1;
        }
        Ok(())
    }

    fn flush(&mut self, out: &mut dyn Output, off: &Offsets) -> Result<()> {
        let mut round = std::mem::take(&mut self.round);
        // a round filled by passes is in scan order, so a stable sort keeps equal m/z so; `carica` joins groups, `pos` orders them
        let ends: Vec<usize> = (self.lo..self.hi)
            .map(|b| get0(&self.base, b) + get0(&self.counts, b) as usize)
            .collect();
        let first = get0(&self.base, self.lo);
        sort_buckets(&mut round, first, &ends, self.per_scansione)?;
        let r = self.emit(out, off, &round);
        self.round = Vec::new();
        r
    }

    fn finish(&mut self, out: &mut dyn Output, off: &Offsets) -> Result<()> {
        let mut b = vec![0; self.fence.len() * T::SIZE];
        b.chunks_exact_mut(T::SIZE)
            .zip(&self.fence)
            .for_each(|(c, v)| v.le(c));
        out.write_at(off.fence, &b)?;
        for (at, arr) in [
            (off.sumint, &self.totals.acc),
            (off.bp_mz, &self.totals.bpm),
            (off.bp_inten, &self.totals.bpy),
        ] {
            let mut bytes = Vec::with_capacity(arr.len() * 8);
            for v in arr.iter() {
                bytes.extend_from_slice(&v.to_le_bytes());
            }
            out.write_at(at, &bytes)?;
        }
        Ok(())
    }
}

struct Info {
    level: u8,
    /// The key that made the section: 0 `all`, 1 `+`, 2 `-` (`ammette`).
    kind: u8,
    ids: Vec<usize>,
    f32: bool,
    n_peaks: u64,
    off: Offsets,
}

/// Whether the scans of polarity `pol` belong to a section made by key `kind`.
fn ammette(kind: u8, pol: i8) -> bool {
    match kind {
        0 => true,
        1 => pol == 1 || pol == 0,
        _ => pol == -1 || pol == 0,
    }
}

/// The scans of one level and polarity, as pass 1 of the builder sees them: the peaks per 1-unit bucket of m/z and, while they fit, the peaks themselves.
/// A section is the union of the groups it admits, so pass 1 can run before the table (and so the sections) is known.
struct Group {
    level: u8,
    polarity: i8,
    counts: Vec<u32>,
    /// The same as seen after rounding the m/z to 32 bits (where a section holds `f32`: only level 1).
    counts32: Vec<u32>,
    n: u64,
    /// The peaks are kept rounded to 32 bits (`kept32`, 12 B a peak instead of 24): MS1 of a high-resolution file, whose sections hold `f32`.
    f32: bool,
    /// In scan order; `pos` is the number of the scan in the file.
    kept: Vec<Peak<f64>>,
    kept32: Vec<Peak<f32>>,
}

impl Group {
    fn nuovo(level: u8, polarity: i8, f32: bool) -> Group {
        Group {
            level,
            polarity,
            counts: vec![0; NB],
            counts32: if level == 1 { vec![0; NB] } else { Vec::new() },
            n: 0,
            f32: f32 && level == 1,
            kept: Vec::new(),
            kept32: Vec::new(),
        }
    }

    /// Peak `i` of what is kept, as `(mz, intensity, scan)`.
    fn peak(&self, i: usize) -> Option<(f64, f64, u32)> {
        if !self.f32 {
            return self.kept.get(i).map(|p| (p.mz, p.it, p.pos));
        }
        self.kept32
            .get(i)
            .map(|p| (p.mz.to64(), p.it.to64(), p.pos))
    }

    /// One peak: counted, then kept (`keep`) or sent to the scratch file (`scorta`, when there is one).
    #[allow(clippy::indexing_slicing, clippy::cast_possible_truncation)] // `bucket` is below `NB`; `f32` peaks are what the section writes
    fn put(
        &mut self,
        keep: bool,
        Peak { mz, it, pos }: Peak<f64>,
        scorta: Option<(&mut Parts, &mut dyn Spill)>,
    ) -> Result<()> {
        self.counts[bucket(mz)] += 1;
        if self.level == 1 {
            self.counts32[bucket(f64::from(mz as f32))] += 1;
        }
        if self.f32 {
            // the values the section writes (`Num::from64`); the scratch file splits them by the bucket of the rounded m/z
            let (mz, it) = (mz as f32, it as f32);
            if keep {
                self.kept32.push(Peak { mz, it, pos });
            } else if let Some((parti, spill)) = scorta {
                parti.push32(spill, mz, it, pos)?;
            }
        } else if keep {
            self.kept.push(Peak { mz, it, pos });
        } else if let Some((parti, spill)) = scorta {
            parti.push(spill, mz, it, pos, self.level == 1)?;
        }
        Ok(())
    }

    fn held(&self) -> usize {
        // capacity, not length: a vector that doubles holds up to twice what it uses
        self.kept.capacity() * std::mem::size_of::<Peak<f64>>()
            + self.kept32.capacity() * std::mem::size_of::<Peak<f32>>()
    }

    fn leave(&mut self) {
        self.kept = Vec::new();
        self.kept32 = Vec::new();
    }
}

/// Pass 1 of the builder: the groups, filled one scan at a time. `budget / 4` bytes of peaks (counted by capacity: a growing vector briefly holds twice) are kept; past that, with a scratch file (`spill`) they go to it
/// split by m/z (`mzidx_spill`) and the rounds read them from there; without one they are dropped and the rounds decode again.
pub(crate) struct First<'a> {
    groups: Vec<Group>,
    keep: bool,
    budget: usize,
    visti: usize,
    spill: Option<&'a mut dyn Spill>,
    parts: Option<Parts>,
    /// Whether the MS1 sections will hold `f32` (`ScanTable::hr1`): known before pass 1 for an mzML, guessed from the first MS1 scan for a reader
    /// (`indovina`); a wrong guess of `true` is undone by `build_after`.
    hr1: Option<bool>,
}

impl<'a> First<'a> {
    pub(crate) fn new(budget: usize, spill: Option<&'a mut dyn Spill>) -> First<'a> {
        First {
            groups: Vec::new(),
            keep: true,
            budget,
            visti: 0,
            spill,
            parts: None,
            hr1: None,
        }
    }

    /// `hr1` as the table says it (an mzML) or as the scans seen so far say it (a reader), if it is not known yet; the groups made from now on keep their peaks so.
    pub(crate) fn guess(&mut self, hr1: bool) {
        self.hr1.get_or_insert(hr1);
    }

    /// The next scan of the file, with the level and polarity (+1, -1, 0) of its row.
    #[allow(clippy::indexing_slicing, clippy::cast_possible_truncation)] // the indexes come from the table, checked against `n_scans`
    pub(crate) fn add(&mut self, level: u8, polarity: i8, sp: &Spectrum) -> Result<()> {
        let gi = match self
            .groups
            .iter()
            .position(|g| g.level == level && g.polarity == polarity)
        {
            Some(i) => i,
            None => {
                self.groups
                    .push(Group::nuovo(level, polarity, self.hr1 == Some(true)));
                self.groups.len() - 1
            }
        };
        let g = &mut self.groups[gi];
        let n = sp.mz.len();
        let pos = self.visti as u32;
        if self.keep {
            if g.f32 {
                reserve(&mut g.kept32, n)?;
            } else {
                reserve(&mut g.kept, n)?;
            }
        }
        for j in 0..n {
            let spill = self.spill.as_deref_mut().map(|s| s as &mut dyn Spill);
            let scorta = self.parts.as_mut().zip(spill);
            let (mz, it) = (sp.mz[j], sp.intensity_f64(j));
            g.put(self.keep, Peak { mz, it, pos }, scorta)?;
        }
        g.n += n as u64;
        self.visti += 1;
        self.too_dense()?;
        if self.keep {
            let held: usize = self.groups.iter().map(Group::held).sum();
            if held > self.budget / 4 {
                self.keep = false;
                if let Some(sp) = self.spill.as_deref_mut() {
                    self.parts = Some(start(&mut self.groups, sp)?);
                }
                self.groups.iter_mut().for_each(Group::leave);
            }
        }
        Ok(())
    }
}

/// The budget ran out with a scratch file: what is kept goes to it in the order of the scans (the groups merged by scan number), and the next scans follow it.
#[allow(clippy::indexing_slicing, clippy::cast_possible_truncation)] // the indexes come from the groups just counted; `f32` groups hold widened `f32` values
fn start(groups: &mut [Group], sp: &mut dyn Spill) -> Result<Parts> {
    let mut counts = vec![0u64; NB];
    for g in groups.iter() {
        for (c, &x) in counts.iter_mut().zip(&g.counts) {
            *c += u64::from(x);
        }
    }
    let mut parts = Parts::new(&counts);
    let mut next = vec![0usize; groups.len()];
    loop {
        // the group whose next scan comes first (the first group on a tie); its peaks of that scan follow one another, so they go as a run
        let mut best: Option<(usize, u32)> = None;
        for (i, g) in groups.iter().enumerate() {
            if let Some(p) = g.peak(next[i])
                && best.is_none_or(|(_, b)| p.2 < b)
            {
                best = Some((i, p.2));
            }
        }
        let Some((i, pos)) = best else {
            break;
        };
        while let Some((mz, it, p)) = groups[i].peak(next[i]) {
            if p != pos {
                break;
            }
            next[i] += 1;
            if groups[i].f32 {
                // the kept values are `f32` widened: narrowing them back is exact
                parts.push32(sp, mz as f32, it as f32, pos)?;
            } else {
                parts.push(sp, mz, it, pos, groups[i].level == 1)?;
            }
        }
    }
    Ok(parts)
}

#[cfg(test)]
mod tests_start;

mod dense;
use dense::{round_cap, slice_refusal};

fn pad(n: u64) -> u64 {
    (ALIGN - n % ALIGN) % ALIGN
}

fn f64_bytes(v: &[f64]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

/// A pass over the stream: calls the function for every spectrum in file order.
pub type Pass<'a> = dyn FnMut(&mut dyn FnMut(Spectrum)) -> Result<()> + 'a;

/// Builds the index. `pass` decodes the whole stream once per call (it must start from the beginning every time).
/// `nativo`: the rows locate the scans in a vendor file set (`idxread::READER_FLAG`), otherwise in an mzML; both are version 5 (the rows have the fill-time column 23 and the end-time column 24).
#[allow(clippy::indexing_slicing, clippy::cast_possible_truncation)] // the indexes come from the table, checked against `n_scans`
pub fn build(
    table: &ScanTable,
    pass: &mut Pass,
    out: &mut dyn Output,
    budget: usize,
    nativo: bool,
) -> Result<Stats> {
    build_with_spill(table, pass, out, budget, nativo, None, None, None)
}

/// `build` with a scratch file (`mzidx_spill`) for the peaks that do not fit in `budget`: the stream is decoded once whatever its size. `stop` is set
/// when pass 1 fails (a refusal, a bad scan): a pass that can stop reading there (`late::Fermabile`) skips the rest. Indexes come from the table.
#[allow(clippy::indexing_slicing, clippy::cast_possible_truncation)]
#[allow(clippy::too_many_arguments)]
pub fn build_with_spill(
    table: &ScanTable,
    pass: &mut Pass,
    out: &mut dyn Output,
    budget: usize,
    nativo: bool,
    spill: Option<&mut dyn Spill>,
    late_source: Option<&mut dyn FnMut() -> Result<String>>,
    stop: Option<&std::cell::Cell<bool>>,
) -> Result<Stats> {
    let n_scans = table.level.len();
    if table.polarity.len() != n_scans || table.rt.len() != n_scans || table.tic.len() != n_scans {
        return Err(Error::new("err.file.index").with("detail", "scan table"));
    }
    // -- pass 1: count (and keep, while it fits)
    let mut before = First::new(budget, spill);
    before.guess(table.hr1);
    let mut failure: Option<Error> = None;
    {
        let mut on = |sp: Spectrum| {
            if failure.is_some() {
                return;
            }
            let seen = before.visti;
            if seen >= n_scans {
                failure =
                    Some(Error::new("err.file.index").with("detail", "more spectra than scans"));
                return;
            }
            if let Err(e) = before.add(table.level[seen], table.polarity[seen], &sp) {
                failure = Some(e);
                stop.inspect(|s| s.set(true));
            }
        };
        // a pass stopped on purpose ends with an error of its own: the failure that stopped it is the answer
        let read = pass(&mut on);
        failure.map_or(read, Err)?;
    }
    build_after(table, before, pass, out, budget, nativo, late_source, None)
}

/// Writes the scan rows at an offset of the index and says how long they are.
pub(crate) type RowsTo<'a> = &'a mut dyn FnMut(&mut dyn Output, u64) -> Result<u64>;

/// The rest of the build once pass 1 has run (`prima`, which counted `table.level.len()` scans): the layout, the arrays of the scans and the peaks,
/// in rounds of buckets decoded again by `pass` when they did not fit. `rows` writes the scan rows at an offset, before the peaks are loaded, and returns their
/// length: a reader's rows are then freed instead of standing in `table.scans_json` (empty) through the build.
#[allow(clippy::too_many_arguments)]
#[allow(clippy::indexing_slicing, clippy::cast_possible_truncation)] // the indexes come from the table, checked against `n_scans`
pub(crate) fn build_after(
    table: &ScanTable,
    mut before: First,
    pass: &mut Pass,
    out: &mut dyn Output,
    budget: usize,
    nativo: bool,
    late_source: Option<&mut dyn FnMut() -> Result<String>>,
    rows: Option<RowsTo<'_>>,
) -> Result<Stats> {
    let (version, flags) = if nativo {
        (5u32, crate::idxread::READER_FLAG)
    } else {
        (5, 0)
    };
    let n_scans = table.level.len();
    if table.polarity.len() != n_scans || table.rt.len() != n_scans || table.tic.len() != n_scans {
        return Err(Error::new("err.file.index").with("detail", "scan table"));
    }
    if before.visti != n_scans {
        return Err(Error::new("err.file.index").with(
            "detail",
            format!("{} spectra, {n_scans} scans", before.visti),
        ));
    }
    if !table.hr1 && before.groups.iter().any(|g| g.f32) {
        // pass 1 guessed 32-bit MS1 peaks for a file that is not high-resolution: what it kept or spilled is rounded, so the rounds decode again
        before.keep = false;
        before.parts = None;
        before.spill = None;
        before.groups.iter_mut().for_each(Group::leave);
    }
    let keep = before.keep;
    let mut passes = 1usize;
    // -- the groups of scans (level x polarity), those with the same members share a section
    // the levels present, ascending: a presence table instead of sorting a copy of the level of every scan (no sort routine for bytes in the module)
    let mut seen = [false; 256];
    table
        .level
        .iter()
        .for_each(|&l| seen[usize::from(l)] = true);
    let levels: Vec<u8> = (0..=u8::MAX).filter(|&l| seen[usize::from(l)]).collect();
    let mut infos: Vec<Info> = Vec::new();
    let mut keys: Vec<(String, usize)> = Vec::new();
    for &level in &levels {
        for (kind, (pol, name)) in [(None, "all"), (Some(1i8), "+"), (Some(-1i8), "-")]
            .into_iter()
            .enumerate()
        {
            let ids: Vec<usize> = (0..n_scans)
                .filter(|&i| {
                    table.level[i] == level
                        && pol.is_none_or(|p| table.polarity[i] == p || table.polarity[i] == 0)
                })
                .collect();
            let si = match infos.iter().position(|s| s.level == level && s.ids == ids) {
                Some(si) => si,
                None => {
                    infos.push(Info {
                        level,
                        kind: kind as u8,
                        ids,
                        f32: level == 1 && table.hr1,
                        n_peaks: 0,
                        off: Offsets::default(),
                    });
                    infos.len() - 1
                }
            };
            keys.push((format!("{level}/{name}"), si));
        }
    }
    let mut member: Vec<Vec<(usize, u32)>> = vec![Vec::new(); n_scans];
    for (si, s) in infos.iter().enumerate() {
        for (p, &i) in s.ids.iter().enumerate() {
            member[i].push((si, p as u32));
        }
    }
    let mut secs: Vec<Box<dyn Sect>> = infos
        .iter()
        .map(|s| -> Box<dyn Sect> {
            let mut sec: Box<dyn Sect> = if s.f32 {
                Box::new(Sec::<f32>::new(s.ids.len()))
            } else {
                Box::new(Sec::<f64>::new(s.ids.len()))
            };
            for g in before
                .groups
                .iter()
                .filter(|g| g.level == s.level && ammette(s.kind, g.polarity))
            {
                sec.assorbi(g);
            }
            sec
        })
        .collect();

    // -- layout (as the Python builder)
    let mut pos = HEADER as u64;
    for (s, sec) in infos.iter_mut().zip(&secs) {
        let n = s.ids.len() as u64;
        s.n_peaks = sec.n_peaks();
        let isz = if s.f32 { 4 } else { 8 };
        let nf = s.n_peaks.div_ceil(BLOCK);
        let mut at = |size: u64| {
            pos += pad(pos);
            let o = pos;
            pos += size;
            o
        };
        s.off = Offsets {
            rt: at(8 * n),
            tic: at(8 * n),
            scan_ids: at(8 * n),
            sumint: at(8 * n),
            bp_mz: at(8 * n),
            bp_inten: at(8 * n),
            fence: at(isz * nf),
            mz: at(isz * s.n_peaks),
            inten: at(isz * s.n_peaks),
            pos: at(4 * s.n_peaks),
        };
    }
    pos += pad(pos);
    let out = &mut crc::Summed::new(out, &infos);

    // -- the arrays of the scans
    for s in &infos {
        let rt: Vec<f64> = s.ids.iter().map(|&i| table.rt[i]).collect();
        let tic: Vec<f64> = s.ids.iter().map(|&i| table.tic[i]).collect();
        let ids: Vec<u8> = s
            .ids
            .iter()
            .flat_map(|&i| (i as i64).to_le_bytes())
            .collect();
        out.write_at(s.off.rt, &f64_bytes(&rt))?;
        out.write_at(s.off.tic, &f64_bytes(&tic))?;
        out.write_at(s.off.scan_ids, &ids)?;
    }

    let scans_off = pos;
    let early = rows.map(|write| write(out, scans_off)).transpose()?;

    // -- the peaks, in rounds of buckets
    if keep {
        for (s, sec) in infos.iter().zip(secs.iter_mut()) {
            let da: Vec<&Group> = before
                .groups
                .iter()
                .filter(|g| g.level == s.level && ammette(s.kind, g.polarity))
                .collect();
            let mut rank = vec![0u32; n_scans];
            for (p, &i) in s.ids.iter().enumerate() {
                rank[i] = p as u32;
            }
            sec.load(&da, &rank)?;
            sec.flush(out, &s.off)?;
        }
    } else {
        let (mut parts, mut spill) = (before.parts.take(), before.spill.take());
        if let (Some(p), Some(sp)) = (parts.as_mut(), spill.as_deref_mut()) {
            p.fine(sp)?;
        }
        let costs: Vec<usize> = (0..NB)
            .map(|b| secs.iter().map(|s| s.cost(b)).sum())
            .collect();
        let cost = |b: usize| costs[b];
        // what the build holds whatever the round (table, member lists, per-scan arrays of the sections): `round_cap`
        let fixed = table.scans_json.len()
            + n_scans * (18 + MEMBER_BYTES)
            + infos.iter().map(|s| s.ids.len() * 33).sum::<usize>();
        let round_cap = round_cap(budget, fixed, parts.is_some());
        let mut lo = 0usize;
        while lo < NB {
            let (mut hi, mut used) = (lo, 0usize);
            while hi < NB && (used + cost(hi) <= round_cap || hi == lo && cost(hi) <= budget * 2) {
                used += cost(hi);
                hi += 1;
            }
            if hi == lo {
                return Err(slice_refusal(cost(lo), budget));
            }
            (hi, used) = align(parts.as_ref(), lo, hi, used, &cost);
            if used > 0 {
                for sec in secs.iter_mut() {
                    sec.begin_round(lo, hi)?;
                }
                let mut seen = 0usize;
                let mut failure: Option<Error> = None;
                if let (Some(p), Some(sp)) = (parts.as_ref(), spill.as_deref_mut()) {
                    // the peaks are in the scratch file: no decoding
                    secs.iter_mut().for_each(|s| s.per_scan());
                    read_parts(p, sp, lo, hi, &mut |mz, it, pos| {
                        member[pos as usize]
                            .iter()
                            .try_for_each(|&(si, q)| secs[si].fill_pk(mz, it, q))
                    })?;
                } else {
                    let mut on = |sp: Spectrum| {
                        if failure.is_some() || seen >= n_scans {
                            return;
                        }
                        for &(si, pos) in &member[seen] {
                            if let Err(e) = secs[si].fill(&sp, pos) {
                                failure = Some(e);
                                return;
                            }
                        }
                        seen += 1;
                    };
                    pass(&mut on)?;
                    passes += 1;
                }
                if let Some(e) = failure {
                    return Err(e);
                }
                for (s, sec) in infos.iter().zip(secs.iter_mut()) {
                    sec.flush(out, &s.off)?;
                }
            }
            lo = hi;
        }
    }
    for (s, sec) in infos.iter().zip(secs.iter_mut()) {
        sec.finish(out, &s.off)?;
    }

    // -- the tables, the metadata and last the header
    let scans_len = match early {
        Some(n) => n,
        None => {
            out.write_at(scans_off, &table.scans_json)?;
            table.scans_json.len() as u64
        }
    };
    let mut meta =
        format!("{{\"format\":\"mzidx\",\"version\":{version},\"block\":16384,\"source\":");
    match late_source {
        // the SHA-256 of the file may still be running: it is needed only here
        Some(late) => meta.push_str(&late()?),
        None => meta.push_str(&table.source_json),
    }
    meta.push_str(",\"run\":");
    meta.push_str(&table.run_json);
    meta.push_str(",\"keys\":{");
    for (i, (k, si)) in keys.iter().enumerate() {
        if i > 0 {
            meta.push(',');
        }
        meta.push_str(&format!("\"{k}\":{si}"));
    }
    meta.push_str("},\"sections\":");
    meta.push_str(&crc::sections_json(&infos, out));
    meta.push('}');
    let meta_off = scans_off + scans_len;
    out.write_at(meta_off, meta.as_bytes())?;
    let total = meta_off + meta.len() as u64;
    let mut head = Vec::with_capacity(HEADER);
    head.extend_from_slice(b"MZIDX001");
    head.extend_from_slice(&version.to_le_bytes());
    head.extend_from_slice(&flags.to_le_bytes());
    for v in [meta_off, meta.len() as u64, scans_off, scans_len, total] {
        head.extend_from_slice(&v.to_le_bytes());
    }
    head.resize(HEADER, 0);
    out.write_at(0, &head)?;
    Ok(Stats {
        scans: n_scans,
        peaks: infos.iter().map(|s| s.n_peaks).sum(),
        sections: infos.len(),
        passes,
        bytes: total,
        missing: table.declared.saturating_sub(n_scans),
        damaged: 0,
        damaged_traces: 0,
        rewidth: 0,
    })
}

/// Builds from an mzML read through `Read + Seek` (the file is read again from its start for every pass).
pub fn build_mzml<R: std::io::Read + Seek>(
    table: &ScanTable,
    src: R,
    out: &mut dyn Output,
    budget: usize,
) -> Result<Stats> {
    build_mzml_spill(table, src, out, budget, None)
}

/// `build_mzml` with a scratch file for the peaks that do not fit in `budget` (the mzML is then decoded once).
pub fn build_mzml_spill<R: std::io::Read + Seek>(
    table: &ScanTable,
    src: R,
    out: &mut dyn Output,
    budget: usize,
    spill: Option<&mut dyn Spill>,
) -> Result<Stats> {
    build_mzml_late(table, src, out, budget, spill, None)
}

/// The same for sample `c` of a vendor file set (vendor-file index): every pass reads the scans of `Lettore::index(c)` in order (`mzidx_lettore`).
pub fn build_reader(
    table: &ScanTable,
    l: &mut dyn crate::readers::Reader,
    c: usize,
    out: &mut dyn Output,
    budget: usize,
) -> Result<Stats> {
    let n = l.index(c)?.len();
    build(
        table,
        &mut |on| (0..n).try_for_each(|k| crate::mzidx_reader::spettro(l, c, k).map(&mut *on)),
        out,
        budget,
        true,
    )
}

/// Convenience for tests and small files: the whole index in memory.
pub fn build_mzml_to_vec(
    table: &ScanTable,
    mzml: &[u8],
    budget: usize,
) -> Result<(Vec<u8>, Stats)> {
    let mut out = Cursor::new(Vec::new());
    let st = build_mzml(table, Cursor::new(mzml), &mut out, budget)?;
    Ok((out.into_inner(), st))
}
