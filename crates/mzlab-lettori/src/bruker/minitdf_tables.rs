//! The files of a miniTDF folder (docs/agenti/bruker-minitdf.md): the Parquet tables by column, and the blocks of the two `.bin`.
use super::block::zstd;
use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::ReadAt;
use mzlab_core::readers::Limits;
use mzlab_parquet::{ParquetFile, Source, Values};

pub fn broken(m: &str) -> Error {
    Error::new("err.file.brukerDamaged").with("detail", format!("miniTDF: {m}"))
}

struct Src<'a>(&'a mut dyn ReadAt, u64);

impl Source for Src<'_> {
    fn len(&self) -> u64 {
        self.1
    }
    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> mzlab_parquet::Result<()> {
        self.0
            .read_at(off, buf)
            .map_err(|e| mzlab_parquet::Error::Io(e.key.to_string()))
    }
}

/// A Parquet table whose columns are read by name.
pub struct Table<'a> {
    file: ParquetFile<Src<'a>>,
    pub rows: usize,
}

impl<'a> Table<'a> {
    pub fn open(data: &'a mut dyn ReadAt, dim: u64, limits: &Limits) -> Result<Table<'a>> {
        let caps = mzlab_parquet::Limits {
            values: limits.entries,
            ..mzlab_parquet::Limits::default()
        };
        let file =
            ParquetFile::open(Src(data, dim), caps).map_err(|e| broken(&format!("table: {e}")))?;
        let rows = limits.ok_entries(file.meta.num_rows)?;
        Ok(Table { file, rows })
    }

    fn column(&mut self, name: &str) -> Option<mzlab_parquet::Column> {
        let leaf = self.file.leaf(name)?;
        self.file.read_all(leaf).ok()
    }

    /// The numbers of column `name`, one per row; `NaN` where null or when the table has no such column.
    pub fn nums(&mut self, name: &str) -> Vec<f64> {
        let mut v = self
            .column(name)
            .and_then(|c| c.dense_f64().ok())
            .unwrap_or_default();
        v.resize(self.rows, f64::NAN);
        v
    }

    /// The texts of column `name`, one per row (empty where null).
    pub fn texts(&mut self, name: &str) -> Vec<String> {
        let mut v = match self.column(name) {
            Some(c) => match &c.values {
                Values::Bytes(b) => {
                    let all: Vec<String> = (0..b.len())
                        .map(|i| String::from_utf8_lossy(b.get(i)).into_owned())
                        .collect();
                    c.spread(&all)
                        .into_iter()
                        .map(Option::unwrap_or_default)
                        .collect()
                }
                _ => Vec::new(),
            },
            None => Vec::new(),
        };
        v.resize(self.rows, String::new());
        v
    }

    /// The first value of the binary column `name`, as little-endian doubles (the `Axis` of a calibration).
    pub fn doubles(&mut self, name: &str) -> Vec<f64> {
        match self.column(name).map(|c| c.values) {
            Some(Values::Bytes(b)) if !b.is_empty() => b
                .get(0)
                .chunks_exact(8)
                .map(|x| f64::from_le_bytes(x.try_into().unwrap_or([0; 8])))
                .collect(),
            _ => Vec::new(),
        }
    }
}

/// The block at `offset` of a `.bin`: `u32` length (header included), `u32` count, one zstd frame. Returns the count and the frame.
fn block(d: &mut dyn ReadAt, dim: u64, offset: u64, limits: &Limits) -> Result<(usize, Vec<u8>)> {
    let mut h = [0u8; 8];
    if offset.checked_add(8).is_none_or(|e| e > dim) {
        return Err(broken("block past the end of the file"));
    }
    d.read_at(offset, &mut h)?;
    let word = |i: usize| u32::from_le_bytes([h[i], h[i + 1], h[i + 2], h[i + 3]]);
    let (len, count) = (u64::from(word(0)), u64::from(word(4)));
    if len < 8 || len > limits.byte || offset.saturating_add(len) > dim {
        return Err(broken("block length"));
    }
    let mut z = vec![0u8; (len - 8) as usize];
    d.read_at(offset + 8, &mut z)?;
    Ok((limits.ok_entries(count)?, z))
}

/// The `n` 32-bit words of a frame whose bytes are stored by rank: the `n` lowest first, then the `n` next.
fn words(z: &[u8], n: usize, limits: &Limits) -> Result<Vec<u32>> {
    let b = zstd(z, n.checked_mul(4).ok_or_else(|| broken("size"))?, limits)?;
    Ok((0..n)
        .map(|i| u32::from_le_bytes([b[i], b[n + i], b[2 * n + i], b[3 * n + i]]))
        .collect())
}

/// An MS2 spectrum of `peaks` peaks: all the m/z (`f64`), then all the intensities (`f32`).
pub fn msms(
    d: &mut dyn ReadAt,
    dim: u64,
    offset: u64,
    peaks: usize,
    limits: &Limits,
) -> Result<(Vec<f64>, Vec<f32>)> {
    let (n, z) = block(d, dim, offset, limits)?;
    if n != peaks {
        return Err(broken("peak count differs from the table"));
    }
    let w = words(&z, n.checked_mul(3).ok_or_else(|| broken("size"))?, limits)?;
    let mz = (0..n)
        .map(|i| f64::from_bits(u64::from(w[2 * i]) | u64::from(w[2 * i + 1]) << 32))
        .collect();
    Ok((mz, w[2 * n..].iter().map(|&x| f32::from_bits(x)).collect()))
}

/// The points of an MS1 frame of `peaks` peaks, (TOF index, mobility scan, intensity) sorted by TOF index and then by scan, and the
/// number of its scans. The words are `scans + 1` counts (words 1.. give twice the peaks of each scan), then (TOF delta, intensity)
/// pairs; the index restarts at each scan.
#[allow(clippy::type_complexity)]
pub fn survey(
    d: &mut dyn ReadAt,
    dim: u64,
    offset: u64,
    peaks: usize,
    limits: &Limits,
) -> Result<(Vec<(u64, u32, u64)>, usize)> {
    let (scans, z) = block(d, dim, offset, limits)?;
    let n = peaks
        .checked_mul(2)
        .and_then(|p| p.checked_add(scans + 1))
        .ok_or_else(|| broken("size"))?;
    let w = words(&z, n, limits)?;
    let mut pairs = w[scans + 1..].chunks_exact(2);
    let mut all = Vec::with_capacity(peaks);
    for (scan, &twice) in (0u32..).zip(&w[1..=scans]) {
        // the axis starts one index before the first delta of a scan
        let mut tof = 1u64;
        for _ in 0..twice / 2 {
            let p = pairs.next().ok_or_else(|| broken("peak counts"))?;
            tof += u64::from(p[0]);
            all.push((tof, scan, u64::from(p[1])));
        }
    }
    if all.len() != peaks {
        return Err(broken("peak total"));
    }
    all.sort_unstable_by_key(|p| (p.0, p.1));
    Ok((all, scans))
}
