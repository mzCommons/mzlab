//! Reading of the containers of `store`: by offsets, one column at a time, with the rows and columns a reader asks for.

use mzlab_core::error::Result;
use mzlab_core::idxread::ReadAt;
use mzlab_core::json::{parse, Value};
use std::cell::RefCell;

use crate::facts::FileFacts;
use crate::kin_block::KinBlock;
pub use crate::store_base::Want;
use crate::store_base::{bad, Origin, ALIGN, MAGIC, PIECE};
use crate::table::{Aligned, FileFeatures, IsoBlock, RowIdent, RowMeta};
use crate::tp_block::TpBlock;

/// Bytes in memory as a `ReadAt`.
pub struct Slice<'a>(pub &'a [u8]);

impl ReadAt for Slice<'_> {
    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> Result<()> {
        let a = usize::try_from(off).map_err(|_| bad())?;
        let src = a
            .checked_add(buf.len())
            .and_then(|b| self.0.get(a..b))
            .ok_or_else(bad)?;
        buf.copy_from_slice(src);
        Ok(())
    }
}

/// `error.newerFormat`: the file was written by a newer program (`kind` = `table` for `.mzfeat`, `file` for `.mzfeatf`); it is read-only for this one and never written over.
fn newer(kind: &str, version: u32) -> mzlab_core::error::Error {
    mzlab_core::error::Error::new("error.newerFormat")
        .with("kind", if kind == "table" { "mzfeat" } else { "mzfeatf" })
        .with("version", version)
}

/// The number of a magic `MZFEAT0N` newer than the one this reader knows.
fn newer_magic(m: &[u8]) -> Option<u32> {
    if &m[..6] != b"MZFEAT" || !m[6..].iter().all(u8::is_ascii_digit) {
        return None;
    }
    std::str::from_utf8(&m[6..])
        .ok()?
        .parse()
        .ok()
        .filter(|&n| n > 1)
}

/// A meta of a newer container or pipeline version is refused with `error.newerFormat`.
fn refuse_newer(meta: &Value, kind: &str) -> Result<()> {
    let num = |k: &str| meta.get(k).and_then(|v| v.f64()).map(|v| v as i64);
    let container = if kind == "table" {
        crate::store_base::TABLE_FORMAT_SNR
    } else {
        1
    };
    let feat = crate::FEAT_VERSION as i64;
    if num("version").is_some_and(|v| v > container)
        || num("feat_version").is_some_and(|v| v > feat)
    {
        let v = num("feat_version")
            .filter(|&v| v > feat)
            .or(num("version"))
            .unwrap_or(0);
        return Err(newer(kind, v as u32));
    }
    Ok(())
}

/// A container opened: its meta and where its data start. The arrays are read by offset, one column at a time, never the whole file.
pub(crate) struct Opened {
    pub(crate) meta: Value,
    pub(crate) start: u64,
    /// The piece `col` reads into, kept between calls (grows to the widest piece, never shrinks).
    scratch: RefCell<Vec<u8>>,
}

pub(crate) fn open<R: ReadAt + ?Sized>(r: &mut R, size: u64, kind: &str) -> Result<Opened> {
    let mut h = [0u8; 16];
    if size < 16 {
        return Err(bad());
    }
    r.read_at(0, &mut h)?;
    if &h[..8] != MAGIC {
        if let Some(v) = newer_magic(&h[..8]) {
            return Err(newer(kind, v));
        }
        return Err(bad());
    }
    let n = u64::from_le_bytes(h[8..].try_into().unwrap());
    let end = 16u64
        .checked_add(n)
        .filter(|&e| e <= size)
        .ok_or_else(bad)?;
    // `end <= size`, so `n` fits the file; on a 32-bit target a longer meta is refused rather than truncated
    let n = usize::try_from(n).map_err(|_| bad())?;
    let mut text = mzlab_core::budget::try_vec::<u8>(n)?;
    text.resize(n, 0);
    r.read_at(16, &mut text)?;
    let meta = parse(&text)?;
    if meta.get("format").and_then(|v| v.str()) != Some(kind) {
        return Err(bad());
    }
    refuse_newer(&meta, kind)?;
    let opened = Opened {
        meta,
        start: end.div_ceil(ALIGN as u64) * ALIGN as u64,
        scratch: RefCell::default(),
    };
    opened.check(size)?;
    Ok(opened)
}

/// A count or an offset of the meta: a whole number from 0 to 2^53 (the JSON number is a double; a negative, fractional or absurd one is a damaged file, never a silent 0 or a saturated cast).
fn whole(e: &Value, k: &str) -> Result<u64> {
    e.get(k)
        .and_then(|v| v.f64())
        .filter(|v| v.fract() == 0.0 && (0.0..=9007199254740992.0).contains(v))
        .map(|v| v as u64)
        .ok_or_else(bad)
}

impl Opened {
    /// The rows of the m/z column (sorted) below `x`, as `partition_point(|m| m < x)`, by halving with 8 bytes read a step, not the whole column: a
    /// slab of the alignment asks it of every file.
    fn mz_rank<R: ReadAt + ?Sized>(&self, r: &mut R, size: u64, x: f64) -> Result<usize> {
        let (count, off) = self.entry("mz", "f64")?;
        let end = u64::try_from(count)
            .ok()
            .and_then(|n| n.checked_mul(8))
            .and_then(|n| off.checked_add(n));
        if end.is_none_or(|e| e > size) {
            return Err(bad());
        }
        let (mut a, mut b, mut v) = (0usize, count, [0u8; 8]);
        while a < b {
            let mid = a + (b - a) / 2;
            r.read_at(off + mid as u64 * 8, &mut v)?;
            if f64::from_le_bytes(v) < x {
                a = mid + 1;
            } else {
                b = mid;
            }
        }
        Ok(a)
    }

    /// `(count, offset)` of the array `name` when it has `dtype`.
    pub(crate) fn entry(&self, name: &str, dtype: &str) -> Result<(usize, u64)> {
        let e = self.meta.get("arrays").map(|a| a.arr()).unwrap_or(&[]);
        let e = e
            .iter()
            .find(|x| x.get("name").and_then(|v| v.str()) == Some(name))
            .ok_or_else(bad)?;
        if e.get("dtype").and_then(|v| v.str()) != Some(dtype) {
            return Err(bad());
        }
        let off = self
            .start
            .checked_add(whole(e, "offset")?)
            .ok_or_else(bad)?;
        Ok((usize::try_from(whole(e, "count")?).map_err(|_| bad())?, off))
    }

    /// Rows `rows` (all when `None`) of the array `name`, decoded `N` bytes at a time and read in pieces.
    pub(crate) fn col<R: ReadAt + ?Sized, T, const N: usize>(
        &self,
        r: &mut R,
        size: u64,
        name: &str,
        dtype: &str,
        rows: Option<(usize, usize)>,
        dec: fn([u8; N]) -> T,
    ) -> Result<Vec<T>> {
        let (count, off) = self.entry(name, dtype)?;
        let (a, b) = rows.map_or((0, count), |(a, b)| (a.min(count), b.min(count)));
        // `count * N` cannot overflow once it lies inside the file, and `a <= b <= count` keeps every offset below it
        let bytes = count
            .checked_mul(N)
            .and_then(|n| u64::try_from(n).ok())
            .ok_or_else(bad)?;
        let end = off.checked_add(bytes).ok_or_else(bad)?;
        if end > size || b < a {
            return Err(bad());
        }
        let mut out = mzlab_core::budget::try_vec::<T>(b - a)?;
        // at most PIECE * N bytes, the piece the reader works on (a few rows of a slab do not zero a whole piece)
        let mut buf = self.scratch.borrow_mut();
        let need = (b - a).min(PIECE) * N;
        if buf.len() < need {
            buf.resize(need, 0);
        }
        let mut at = a;
        while at < b {
            let k = (b - at).min(PIECE);
            r.read_at(off + (at * N) as u64, &mut buf[..k * N])?;
            out.extend(
                buf[..k * N]
                    .chunks_exact(N)
                    .map(|c| dec(c.try_into().unwrap())),
            );
            at += k;
        }
        Ok(out)
    }
}

macro_rules! cols {
    ($o:ident, $r:ident, $n:ident, $rows:ident; $($f:ident: $ty:ident),*) => {
        FileFeatures { $( $f: cols!(@one $o, $r, $n, $rows, $f, $ty), )* ..FileFeatures::default() }
    };
    (@one $o:ident, $r:ident, $n:ident, $rows:ident, $f:ident, f64) => { $o.col($r, $n, stringify!($f), "f64", $rows, f64::from_le_bytes)? };
    (@one $o:ident, $r:ident, $n:ident, $rows:ident, $f:ident, f32) => { $o.col($r, $n, stringify!($f), "f32", $rows, f32::from_le_bytes)? };
    (@one $o:ident, $r:ident, $n:ident, $rows:ident, $f:ident, u32) => { $o.col($r, $n, stringify!($f), "u32", $rows, u32::from_le_bytes)? };
    (@one $o:ident, $r:ident, $n:ident, $rows:ident, $f:ident, u16) => { $o.col($r, $n, stringify!($f), "u16", $rows, u16::from_le_bytes)? };
    (@one $o:ident, $r:ident, $n:ident, $rows:ident, $f:ident, u8) => { $o.col($r, $n, stringify!($f), "u8", $rows, |b: [u8; 1]| b[0])? };
    (@one $o:ident, $r:ident, $n:ident, $rows:ident, $f:ident, i8) => { $o.col($r, $n, stringify!($f), "i8", $rows, |b: [u8; 1]| b[0] as i8)? };
}

/// Reads a `.mzfeatf` by offsets: the table and its meta. With `want.mz` only the rows with m/z in the range; with `want.lean` only the columns of the
/// alignment (the others stay empty, so such a table is for `align` and nothing else).
pub fn read_file_from<R: ReadAt>(
    r: &mut R,
    size: u64,
    want: Want,
) -> Result<(FileFeatures, Value)> {
    read_file_dyn(r, size, want)
}

/// The body of `read_file_from`, once for every reader (its columns are many: one copy of them keeps the `.wasm` small).
pub(crate) fn read_file_dyn(
    r: &mut dyn ReadAt,
    size: u64,
    want: Want,
) -> Result<(FileFeatures, Value)> {
    let o = open(r, size, "file")?;
    let rows = match want.mz {
        None => None,
        Some((lo, hi)) => Some((o.mz_rank(r, size, lo)?, o.mz_rank(r, size, hi)?)),
    };
    let mut f = if want.lean {
        let mut f = cols!(o, r, size, rows; mz: f64, rt: f32, left: f32, right: f32, area: f64, height: f32, flags: u8, charge: i8, family_id: u32, role: u8);
        if want.snr {
            f.snr = o.col(r, size, "snr", "f32", rows, f32::from_le_bytes)?;
        }
        f
    } else {
        cols!(o, r, size, rows; mz: f64, rt: f32, left: f32, right: f32, apex: u32, scan_lo: u32, scan_hi: u32, area: f64, height: f32, npts: u16,
            flags: u8, iso_group: u32, charge: i8, shape: f32, snr: f32, fwhm: f32, asym: f32, gaps: u16, qreason: u8, ms2_n: u16, purity: f32,
            area_win: f64, family_id: u32, role: u8, alt: u8)
    };
    if o.has("q3") {
        f.q3 = o.col(r, size, "q3", "f64", rows, f64::from_le_bytes)?;
    }
    f.dt = o
        .col(r, size, "dt", "f64", None, f64::from_le_bytes)?
        .first()
        .copied()
        .ok_or_else(bad)?;
    Ok((f, o.meta))
}

/// The columns `mztol` measures the m/z of a series on.
pub(crate) struct AnchorCols {
    pub mz: Vec<f64>,
    pub rt: Vec<f32>,
    pub height: Vec<f32>,
    pub npts: Vec<u16>,
}

impl AnchorCols {
    /// The rows `ix`, in that order.
    pub fn pick(&self, ix: &[usize]) -> AnchorCols {
        AnchorCols {
            mz: ix.iter().map(|&i| self.mz[i]).collect(),
            rt: ix.iter().map(|&i| self.rt[i]).collect(),
            height: ix.iter().map(|&i| self.height[i]).collect(),
            npts: ix.iter().map(|&i| self.npts[i]).collect(),
        }
    }
}

/// `AnchorCols` of a `.mzfeatf`, by offsets.
pub(crate) fn read_anchor_cols(r: &mut dyn ReadAt, size: u64) -> Result<AnchorCols> {
    let o = open(r, size, "file")?;
    Ok(AnchorCols {
        mz: o.col(r, size, "mz", "f64", None, f64::from_le_bytes)?,
        rt: o.col(r, size, "rt", "f32", None, f32::from_le_bytes)?,
        height: o.col(r, size, "height", "f32", None, f32::from_le_bytes)?,
        npts: o.col(r, size, "npts", "u16", None, u16::from_le_bytes)?,
    })
}

/// The meta of a `.mzfeatf` (name and SHA-256 of the inputs, recipe) and its m/z column, without anything else.
pub fn read_meta_mz(bytes: &[u8]) -> Result<(Value, Vec<f64>)> {
    read_meta_mz_from(&mut Slice(bytes), bytes.len() as u64, |_| Ok(()))
}

/// `read_meta_mz` by offsets: 8 bytes a row and the header, never the other columns. `guard(rows)` runs once the count is known and before the
/// column is allocated, so a caller can refuse a column that does not fit.
pub fn read_meta_mz_from<R: ReadAt + ?Sized>(
    r: &mut R,
    size: u64,
    guard: impl FnOnce(usize) -> Result<()>,
) -> Result<(Value, Vec<f64>)> {
    let o = open(r, size, "file")?;
    guard(o.entry("mz", "f64")?.0)?;
    let mz = o.col(r, size, "mz", "f64", None, f64::from_le_bytes)?;
    Ok((o.meta, mz))
}

/// The meta of a `.mzfeatf` and its number of rows, from the header alone (the columns are checked to lie inside the file, none is read).
pub fn read_meta_rows_from<R: ReadAt + ?Sized>(r: &mut R, size: u64) -> Result<(Value, usize)> {
    let o = open(r, size, "file")?;
    let rows = o.entry("mz", "f64")?.0;
    Ok((o.meta, rows))
}

/// The meta of a `.mzfeat` with its m/z and RT columns, without the rest of the table.
pub fn read_meta_mz_rt(bytes: &[u8]) -> Result<(Value, Vec<f64>, Vec<f64>)> {
    let (mut r, size) = (Slice(bytes), bytes.len() as u64);
    let o = open(&mut r, size, "table")?;
    let mz = o.col(&mut r, size, "mz", "f64", None, f64::from_le_bytes)?;
    let rt = o.col(&mut r, size, "rt", "f64", None, f64::from_le_bytes)?;
    Ok((o.meta, mz, rt))
}

/// The number of file columns of a `.mzfeat`, from its meta only.
pub fn table_n_files(bytes: &[u8]) -> Result<usize> {
    let o = open(&mut Slice(bytes), bytes.len() as u64, "table")?;
    usize::try_from(whole(&o.meta, "files")?).map_err(|_| bad())
}

/// Reads a `.mzfeatf`: the table and its meta.
pub fn read_file(bytes: &[u8]) -> Result<(FileFeatures, Value)> {
    read_file_from(&mut Slice(bytes), bytes.len() as u64, Want::ALL)
}

/// Reads a `.mzfeat` by offsets: the table and its meta.
pub fn read_table_from<R: ReadAt>(r: &mut R, size: u64) -> Result<(Aligned, Value)> {
    let o = open(r, size, "table")?;
    let n_files = usize::try_from(whole(&o.meta, "files")?).map_err(|_| bad())?;
    let rows = None;
    let t = Aligned {
        n_files,
        mz: o.col(r, size, "mz", "f64", rows, f64::from_le_bytes)?,
        rt: o.col(r, size, "rt", "f64", rows, f64::from_le_bytes)?,
        area: o.col(r, size, "area", "f64", rows, f64::from_le_bytes)?,
        height: o.col(r, size, "height", "f32", rows, f32::from_le_bytes)?,
        apex_rt: o.col(r, size, "apex_rt", "f32", rows, f32::from_le_bytes)?,
        width: o.col(r, size, "width", "f32", rows, f32::from_le_bytes)?,
        state: o.col(r, size, "state", "u8", rows, |b: [u8; 1]| b[0])?,
        snr: if o.has("snr") {
            o.col(r, size, "snr", "f32", rows, f32::from_le_bytes)?
        } else {
            Vec::new()
        },
        q3: if o.has("q3") {
            o.col(r, size, "q3", "f64", rows, f64::from_le_bytes)?
        } else {
            Vec::new()
        },
        member_start: o.col(r, size, "member_start", "u32", rows, u32::from_le_bytes)?,
        member_mz: o.col(r, size, "member_mz", "f64", rows, f64::from_le_bytes)?,
        member_rt: o.col(r, size, "member_rt", "f32", rows, f32::from_le_bytes)?,
        member_role: o.col(r, size, "member_role", "u8", rows, |b: [u8; 1]| b[0])?,
        meta: if o.meta.get("summaries").and_then(|v| v.f64()) == Some(1.0) && o.has("rt_lo") {
            RowMeta {
                rt_lo: o.col(r, size, "rt_lo", "f32", rows, f32::from_le_bytes)?,
                rt_hi: o.col(r, size, "rt_hi", "f32", rows, f32::from_le_bytes)?,
                charge: o.col(r, size, "charge", "i8", rows, |b: [u8; 1]| b[0] as i8)?,
                q_shape: o.col(r, size, "q_shape", "f32", rows, f32::from_le_bytes)?,
                q_snr: o.col(r, size, "q_snr", "f32", rows, f32::from_le_bytes)?,
                q_fwhm: o.col(r, size, "q_fwhm", "f32", rows, f32::from_le_bytes)?,
                qreason: o.col(r, size, "qreason", "u8", rows, |b: [u8; 1]| b[0])?,
                iso_m1: o.col(r, size, "iso_m1", "f32", rows, f32::from_le_bytes)?,
                ms2_file: o.col(r, size, "ms2_file", "u32", rows, u32::from_le_bytes)?,
                ms2_purity: o.col(r, size, "ms2_purity", "f32", rows, f32::from_le_bytes)?,
            }
        } else {
            RowMeta::default()
        },
        tp: o.tp(r, size)?,
        ident: if o.meta.get("identity").and_then(|v| v.f64()) == Some(1.0) {
            RowIdent {
                neutral: o.col(r, size, "neutral", "f64", rows, f64::from_le_bytes)?,
                ion: o.col(r, size, "ion", "u8", rows, |b: [u8; 1]| b[0])?,
                src: o.col(r, size, "src", "u8", rows, |b: [u8; 1]| b[0])?,
            }
        } else {
            RowIdent::default()
        },
        iso: if o.meta.get("isotopes").and_then(|v| v.f64()) == Some(1.0) {
            IsoBlock {
                group: o.col(r, size, "iso_group", "u32", rows, u32::from_le_bytes)?,
                charge: o.col(r, size, "iso_charge", "i8", rows, |b: [u8; 1]| b[0] as i8)?,
                family: o.col(r, size, "family", "u32", rows, u32::from_le_bytes)?,
            }
        } else {
            IsoBlock::default()
        },
    };
    Ok((t, o.meta))
}

/// What the meta of a `.mzfeat` or `.mzfeatf` says about its origin: inputs, how they were acquired and the SHA-256 of the samples.
pub fn origin_from_meta(meta: &Value) -> Origin {
    let text = |i: &Value, k: &str| i.get(k).and_then(|v| v.str()).unwrap_or("").to_string();
    let list = |k: &str| meta.get(k).map(|a| a.arr()).unwrap_or(&[]);
    Origin {
        inputs: list("inputs")
            .iter()
            .map(|i| (text(i, "name"), text(i, "sha256")))
            .collect(),
        facts: list("columns").iter().map(FileFacts::from_json).collect(),
        samples: meta.get("samples").and_then(|v| v.str()).map(String::from),
        times: Vec::new(),
    }
}

/// The names of the files of a table, in the order of its columns, from its meta; empty when the meta does not record one name per file.
pub fn input_names(meta: &Value) -> Vec<String> {
    let names: Vec<String> = origin_from_meta(meta)
        .inputs
        .into_iter()
        .map(|(n, _)| n)
        .collect();
    if meta.get("files").and_then(|v| v.f64()) == Some(names.len() as f64) {
        names
    } else {
        Vec::new()
    }
}

/// `input_names` of a `.mzfeat` read by offsets: only its meta is read.
pub fn table_names<R: ReadAt>(r: &mut R, size: u64) -> Result<Vec<String>> {
    Ok(input_names(&open(r, size, "table")?.meta))
}

/// Where the values of the `f64` array `name` of a `.mzfeat` lie in `bytes`, for a copy of the file that replaces them in place (same length, same meta: the format does not change).
pub fn f64_column_span(bytes: &[u8], name: &str) -> Result<std::ops::Range<usize>> {
    let size = bytes.len() as u64;
    let o = open(&mut Slice(bytes), size, "table")?;
    let (count, off) = o.entry(name, "f64")?;
    let (a, len) = (
        usize::try_from(off).map_err(|_| bad())?,
        count.checked_mul(8).ok_or_else(bad)?,
    );
    let end = a
        .checked_add(len)
        .filter(|&e| e <= bytes.len())
        .ok_or_else(bad)?;
    Ok(a..end)
}

/// Reads a `.mzfeat`: the table and its meta.
pub fn read_table(bytes: &[u8]) -> Result<(Aligned, Value)> {
    read_table_from(&mut Slice(bytes), bytes.len() as u64)
}

/// The `evid` section of a `.mzfeat` of a series: the JSON bytes of the graph of the proofs (empty when none was written).
pub fn read_evid(bytes: &[u8]) -> Result<Vec<u8>> {
    let mut r = Slice(bytes);
    let size = bytes.len() as u64;
    open(&mut r, size, "table")?.col(&mut r, size, "evid", "u8", None, |b: [u8; 1]| b[0])
}

/// The kinetic columns of a `.mzfeat` (`kinetic-cols/1`); empty when it has none.
pub fn read_kin(bytes: &[u8]) -> Result<KinBlock> {
    let mut r = Slice(bytes);
    let size = bytes.len() as u64;
    let o = open(&mut r, size, "table")?;
    let Some(conditions) = KinBlock::conditions_of(&o.meta) else {
        return Ok(KinBlock::default());
    };
    let mut f = |n: &str| o.col(&mut r, size, n, "f64", None, f64::from_le_bytes);
    let (max_t0, max_blank, treated_dark) = (
        f("kin_max_t0")?,
        f("kin_max_blank")?,
        f("kin_treated_dark")?,
    );
    let (t_max, t_half) = (f("kin_t_max")?, f("kin_t_half")?);
    let class = o.col(&mut r, size, "kin_class", "u8", None, |b: [u8; 1]| b[0])?;
    Ok(KinBlock {
        conditions,
        class,
        max_t0,
        max_blank,
        treated_dark,
        t_max,
        t_half,
    })
}

impl Opened {
    /// Every array of the directory lies inside the file (a truncated file is refused even when the reader does not want the missing arrays).
    fn check(&self, size: u64) -> Result<()> {
        for e in self.meta.get("arrays").map(|a| a.arr()).unwrap_or(&[]) {
            let width = match e.get("dtype").and_then(|v| v.str()) {
                Some("f64") => 8,
                Some("f32" | "u32") => 4,
                Some("u16") => 2,
                Some("u8" | "i8") => 1,
                _ => return Err(bad()),
            };
            let (offset, count) = (whole(e, "offset")?, whole(e, "count")?);
            let end = self
                .start
                .checked_add(offset)
                .and_then(|a| a.checked_add(count.checked_mul(width)?));
            if end.is_none_or(|e| e > size) {
                return Err(bad());
            }
        }
        Ok(())
    }

    /// The block `tp/2` when the meta has it.
    fn tp<R: ReadAt>(&self, r: &mut R, size: u64) -> Result<TpBlock> {
        let Some(m) = self.meta.get("tp") else {
            return Ok(TpBlock::default());
        };
        // the block of the first version had Italian keys: it is refused, never converted (`tp/2` names are English)
        if m.get("schema").and_then(|v| v.str()) != Some(crate::tp_block::TP_SCHEMA) {
            return Err(mzlab_core::error::Error::new("error.mzfeat.tpFormat"));
        }
        let mut col = |name: &str| self.col(r, size, name, "u8", None, |b: [u8; 1]| b[0]);
        Ok(TpBlock {
            status: col("tp_status")?,
            notes: col("tp_notes")?,
            via: col("tp_via")?,
            kinship: col("tp_kinship")?,
            ..TpBlock::from_meta(m)
        })
    }

    /// Whether the container has an array called `name` (the tables of format 1 lack the summaries of the rows).
    fn has(&self, name: &str) -> bool {
        let e = self.meta.get("arrays").map(|a| a.arr()).unwrap_or(&[]);
        e.iter()
            .any(|x| x.get("name").and_then(|v| v.str()) == Some(name))
    }
}
