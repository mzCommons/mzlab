//! The alignment with its gap filling handed out, for the browser: the workers of the page share no memory, so the worker that aligns gives the others a
//! `context` (the few columns a fill reads), each finds the cells of whole files (`fill_cells`), and `Pending::finish` applies them in file order.
//! The table is the one `align_and_fill_progress` gives.

use mzlab_core::budget::MemBudget;
use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::{Index, ReadAt};

use super::{align_inner, row_meta, Stored};
use crate::gapfill::{fill_apply, fill_find_in, FillParams, Filled};
use crate::lrscreen_offset::Shifted;
use crate::recipe::Recipe;
use crate::rtmap::RtMap;
use crate::series::{after_fill, Prefill};
use crate::spill::Spill;
use crate::table::Aligned;
use crate::trace::Params;

/// A table is handed out only when its cells are filled file by file from a decision already made on each file.
pub(super) fn splittable(r: &Recipe, n: usize) -> bool {
    n > 1 && r.fill_gaps && r.peak_finder.is_none() && r.screen.centroid_files.len() == n
}

/// An alignment either done or waiting for the cells of its files.
pub enum Begun {
    Done(Box<Aligned>),
    Pending(Box<Pending>),
}

/// The table before its gap filling, with the recipe the run resolved (offsets and RT shifts set).
pub struct Pending {
    pre: Prefill,
    r: Recipe,
}

/// `align_and_fill_progress` stopping before the gap filling when it can be split (else the finished table). Same arguments.
pub fn begin<R: ReadAt>(
    src: &mut dyn Stored,
    budget: &MemBudget,
    r: &Recipe,
    mut open: impl FnMut(usize) -> Result<Index<R>>,
    spill: Option<&mut dyn Spill>,
    par_open: Option<&crate::series::FillOpen<R>>,
    progress: &mut dyn FnMut(usize, usize),
) -> Result<Begun> {
    let mut held = None;
    let (table, _) = crate::lrscreen_offset::apply(src, r, &mut open, |src, r, open| {
        align_inner(
            src,
            budget,
            r,
            open,
            spill,
            par_open,
            progress,
            Some(&mut held),
        )
    })?;
    Ok(match held {
        Some(pre) => Begun::Pending(Box::new(Pending { pre, r: r.clone() })),
        None => Begun::Done(Box::new(table)),
    })
}

impl Pending {
    pub fn files(&self) -> usize {
        self.pre.table.n_files
    }

    /// The recipe to write the table with.
    pub fn recipe(&self) -> &Recipe {
        &self.r
    }

    /// What `fill_cells` needs of this alignment, for any of its files.
    pub fn context(&self) -> Vec<u8> {
        let (t, r, n) = (&self.pre.table, &self.r, self.files());
        let mut w = Writer(Vec::new());
        w.u64(n as u64);
        w.u64(r.detect.budget as u64);
        w.u64(r.detect.polarity.map_or(0, |p| p as i64) as u64);
        for k in 0..n {
            let f = FillParams {
                mz_shift: r.screen.offsets.get(k),
                floor: r.screen.fill_floor(k, r.fill.floor),
                join_gap: r.align.ion.join_gap.unwrap_or(0.0),
                join_ppm: r.align.ion.ppm,
                ..r.fill
            };
            for v in [f.floor, f.ppm, f.rt_tol, f.mz_shift, f.join_gap, f.join_ppm] {
                w.u64(v.to_bits());
            }
            for v in [f.min_points, f.max_gap, f.long_trace] {
                w.u64(v as u64);
            }
            w.u64(u64::from(f.xic) | u64::from(f.foot) << 1);
            w.u64(u64::from(r.screen.centroid_files[k]));
        }
        w.f64s(&crate::rtref_align::applied(n, r));
        match &self.pre.map {
            Some(m) => {
                w.u64(1);
                w.u64(m.n_files as u64);
                w.u64(m.n_anchors as u64);
                w.u64(m.n_active as u64);
                w.f64s(&m.grid);
                w.f64s(&m.shift);
                w.f64s(&m.rms);
                w.u64s(m.per_file.iter().map(|&v| v as u64));
            }
            None => w.u64(0),
        }
        w.f64s(&t.mz);
        w.f64s(&t.rt);
        w.u64s(t.apex_rt.iter().map(|v| u64::from(v.to_bits())));
        w.u64s(t.width.iter().map(|v| u64::from(v.to_bits())));
        w.u64s(t.state.iter().map(|&v| u64::from(v)));
        w.u64s(t.member_start.iter().map(|&v| u64::from(v)));
        w.f64s(&t.member_mz);
        w.u64s(t.member_rt.iter().map(|v| u64::from(v.to_bits())));
        w.0
    }

    /// Applies the cells of every file (`cells[k]` = what `fill_cells` gave for file `k`) and finishes the table. `src` is the source `begin` read.
    pub fn finish(self, src: &mut dyn Stored, cells: &[Vec<u8>]) -> Result<(Aligned, Recipe)> {
        let n = self.files();
        if cells.len() != n {
            return Err(bad());
        }
        let Pending { pre, r } = self;
        let mut table = pre.table;
        for (k, c) in cells.iter().enumerate() {
            let found = decode_cells(c, table.len())?;
            fill_apply(&mut table, k, &found);
        }
        after_fill(&mut table, &r, pre.one_pol);
        let offsets = r.screen.offsets.all();
        if offsets.is_empty() {
            row_meta(&mut table, src, &r)?;
        } else {
            row_meta(
                &mut table,
                &mut Shifted {
                    inner: src,
                    offsets,
                },
                &r,
            )?;
        }
        Ok((table, r))
    }
}

/// The cells file `k` fills, from the `context` of a `Pending` and the index of the file (opened with or without its scan table).
pub fn fill_cells<R: ReadAt>(context: &[u8], k: usize, index: &mut Index<R>) -> Result<Vec<u8>> {
    let mut c = Reader(context);
    let n = c.len()?;
    let params = Params {
        budget: c.u64()? as usize,
        polarity: match c.u64()? as i64 {
            0 => None,
            p => Some(p as i8),
        },
        ..Params::default()
    };
    let mut mine = None;
    for j in 0..n {
        let floats = [c.f64()?, c.f64()?, c.f64()?, c.f64()?, c.f64()?, c.f64()?];
        let counts = [c.u64()?, c.u64()?, c.u64()?].map(|v| v as usize);
        let (flags, centroid) = (c.u64()?, c.u64()?);
        if j == k {
            let fill = FillParams {
                floor: floats[0],
                ppm: floats[1],
                rt_tol: floats[2],
                mz_shift: floats[3],
                join_gap: floats[4],
                join_ppm: floats[5],
                min_points: counts[0],
                max_gap: counts[1],
                long_trace: counts[2],
                xic: flags & 1 != 0,
                foot: flags & 2 != 0,
            };
            mine = Some((fill, centroid != 0));
        }
    }
    let (fill, centroid) = mine.ok_or_else(bad)?;
    let shifts = c.f64s()?;
    let map = if c.u64()? == 0 {
        None
    } else {
        Some(RtMap {
            n_files: c.len()?,
            n_anchors: c.u64()? as usize,
            n_active: c.u64()? as usize,
            grid: c.f64s()?,
            shift: c.f64s()?,
            rms: c.f64s()?,
            per_file: c.u64s(|v| v as usize)?,
        })
    };
    let table = Aligned {
        n_files: n,
        mz: c.f64s()?,
        rt: c.f64s()?,
        apex_rt: c.u64s(|v| f32::from_bits(v as u32))?,
        width: c.u64s(|v| f32::from_bits(v as u32))?,
        state: c.u64s(|v| v as u8)?,
        member_start: c.u64s(|v| v as u32)?,
        member_mz: c.f64s()?,
        member_rt: c.u64s(|v| f32::from_bits(v as u32))?,
        ..Aligned::default()
    };
    let map = map.as_ref();
    let mut centroids = crate::lrscreen::centroids_decided(index, centroid)?;
    let found = match centroids.as_mut() {
        Some(c) => fill_find_in(&mut c.index, &table, k, map, &params, &fill, &shifts)?,
        None => {
            drop(centroids);
            fill_find_in(index, &table, k, map, &params, &fill, &shifts)?
        }
    };
    let mut w = Writer(Vec::new());
    for (row, area, height) in found {
        w.u64(row as u64);
        w.u64(area.to_bits());
        w.u64(u64::from(height.to_bits()));
    }
    Ok(w.0)
}

fn decode_cells(b: &[u8], rows: usize) -> Result<Vec<Filled>> {
    let mut c = Reader(b);
    let mut out = Vec::with_capacity(b.len() / 24);
    while !c.0.is_empty() {
        let row = c.u64()? as usize;
        if row >= rows {
            return Err(bad());
        }
        out.push((row, c.f64()?, f32::from_bits(c.u64()? as u32)));
    }
    Ok(out)
}

fn bad() -> Error {
    Error::new("error.badIndex")
}

/// Little-endian words; a list is its length and its values.
struct Writer(Vec<u8>);

impl Writer {
    fn u64(&mut self, v: u64) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn u64s(&mut self, v: impl ExactSizeIterator<Item = u64>) {
        self.u64(v.len() as u64);
        v.for_each(|x| self.u64(x));
    }
    fn f64s(&mut self, v: &[f64]) {
        self.u64s(v.iter().map(|x| x.to_bits()));
    }
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn u64(&mut self) -> Result<u64> {
        let (head, rest) = self.0.split_first_chunk::<8>().ok_or_else(bad)?;
        self.0 = rest;
        Ok(u64::from_le_bytes(*head))
    }
    fn f64(&mut self) -> Result<f64> {
        self.u64().map(f64::from_bits)
    }
    /// A count that the bytes left can hold.
    fn len(&mut self) -> Result<usize> {
        let n = self.u64()? as usize;
        (n <= self.0.len() / 8).then_some(n).ok_or_else(bad)
    }
    fn u64s<T>(&mut self, of: impl Fn(u64) -> T) -> Result<Vec<T>> {
        let n = self.len()?;
        (0..n).map(|_| self.u64().map(&of)).collect()
    }
    fn f64s(&mut self) -> Result<Vec<f64>> {
        self.u64s(f64::from_bits)
    }
}
