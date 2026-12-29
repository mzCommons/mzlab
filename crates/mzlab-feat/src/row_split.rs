//! The isomers of a feature table: a row whose ion has two or more separate tops in its mobilogram becomes one row for each top. The caller reads the ions of
//! `row_mobility` `ask` with `tops=1`, then those of `parts` (each row in every file with a peak: the whole ion and its bands) with `area=1`, and `split` makes
//! the new table. The area of a cell is shared by the chromatograms of the bands over the peak, so the rows of an ion add up to the row it was.

use std::collections::BTreeMap;

use mzlab_core::error::Result;
use mzlab_core::json::{parse, Out, Value};

use crate::aligned::{Aligned, CELL_ABSENT};
use crate::row_mobility::{
    ask_of, bad_answers, by_file, document, read, request, window, Ask, Row,
};
use crate::samples::Sample;
use crate::store::{write_table_like, Origin};

/// The ids of an ion in the request of `parts`: the row times this, plus 0 for the whole ion or 1.. for its bands.
const PLACES: u32 = 32;

/// The new table and its `row-mobility/1` with the keys `split` (the new ids of each old row) and `whole` (why a row with several tops was left as it was).
pub struct Split {
    /// `None` when no row was split: the table stays as it is, byte for byte.
    pub table: Option<Vec<u8>>,
    pub doc: String,
}

/// The bands of the rows with more than one top, from the answers with `tops=1`. A row that is a band already is left alone.
fn bands(t: &Aligned, answers: &[Value]) -> Result<BTreeMap<usize, Vec<[f64; 2]>>> {
    let (got, _) = by_file(t.n_files, answers)?;
    let mut out = BTreeMap::new();
    for r in got
        .values()
        .flatten()
        .flat_map(|v| v.get("rows").map_or(&[][..], Value::arr))
    {
        let c = r.arr();
        let id = c.first().and_then(Value::f64).ok_or_else(bad_answers)?;
        let row = t.row_of_id(id as u32).ok_or_else(bad_answers)?;
        let ends = c.last().map_or(&[][..], Value::arr);
        if ends.is_empty() || ends.len() + 1 >= PLACES as usize || t.band.of(row).is_some() {
            continue;
        }
        let mut at = vec![f64::NAN];
        for e in ends {
            at.push(e.f64().ok_or_else(bad_answers)?);
        }
        at.push(f64::NAN);
        out.insert(row, at.windows(2).map(|w| [w[0], w[1]]).collect());
    }
    Ok(out)
}

/// The request of the second reading, as that of `row_mobility`.
pub(crate) fn parts(t: &Aligned, samples: &[Sample], z0: u32, answers: &[Value]) -> Result<String> {
    let mut ions = Vec::new();
    for (row, bands) in bands(t, answers)? {
        let z = ask_of(t, row, z0).map_or(z0, |a| a.z);
        for file in (0..t.n_files).filter(|k| t.measured(row, *k).is_some()) {
            let rt = window(t, row, file);
            let whole = std::iter::once(None).chain(bands.iter().copied().map(Some));
            for (id, band) in (t.id(row) * PLACES..).zip(whole) {
                ions.push((id, row, Ask { file, rt, z }, band));
            }
        }
    }
    Ok(request(t, samples, ions))
}

/// The signal of an ion or of one of its bands in a file.
#[derive(Clone, Copy, Default)]
struct Part {
    at: Row,
    area: f64,
    height: f64,
    rt: f64,
}

type Parts = BTreeMap<(u32, usize), Part>;

/// The cells of one old row for its bands: `None` when a file with a peak did not say how it is shared.
struct Cells<'a> {
    t: &'a Aligned,
    row: usize,
    n: u32,
    parts: &'a Parts,
}

impl Cells<'_> {
    /// The whole ion (0) or the band `b` (1..) in `file`.
    fn part(&self, b: u32, file: usize) -> Option<&Part> {
        self.parts.get(&(self.t.id(self.row) * PLACES + b, file))
    }
    fn total(&self, file: usize) -> f64 {
        (1..=self.n)
            .filter_map(|b| self.part(b, file))
            .map(|p| p.area)
            .sum()
    }
    fn complete(&self) -> bool {
        let files = (0..self.t.n_files).filter(|k| self.t.measured(self.row, *k).is_some());
        files
            .into_iter()
            .all(|k| self.part(0, k).is_some() && self.total(k) > 0.0)
    }
    /// Appends the row of band `b` to `out`; answers how far its peak is from that of the whole ion (min) in the file where it is largest.
    fn push(&self, out: &mut Aligned, b: u32, band: [f64; 2]) {
        let (t, nf) = (self.t, self.t.n_files);
        let shift = self.shift(b);
        out.push_row(t, self.row);
        *out.rt.last_mut().expect("a row was added") += shift;
        if let (Some(lo), Some(hi)) = (out.meta.rt_lo.last_mut(), out.meta.rt_hi.last_mut()) {
            *lo += shift as f32;
            *hi += shift as f32;
        }
        out.band.push(band);
        let to = out.area.len() - nf;
        for k in (0..nf).filter(|k| t.measured(self.row, *k).is_some()) {
            let (c, whole) = (to + k, self.part(0, k).copied().unwrap_or_default());
            match self.part(b, k).filter(|p| p.area > 0.0) {
                Some(p) => {
                    let height = (p.height / whole.height) as f32;
                    out.area[c] *= p.area / self.total(k);
                    out.height[c] *= height;
                    out.apex_rt[c] += (p.rt - whole.rt) as f32;
                    if let Some(x) = out.snr.get_mut(c) {
                        *x *= height;
                    }
                }
                None => {
                    (out.area[c], out.height[c], out.state[c]) = (0.0, 0.0, CELL_ABSENT);
                    (out.apex_rt[c], out.width[c]) = (f32::NAN, f32::NAN);
                    if let Some(x) = out.snr.get_mut(c) {
                        *x = f32::NAN;
                    }
                }
            }
        }
    }
    fn shift(&self, b: u32) -> f64 {
        let (mut top, mut shift) = (0.0, 0.0);
        for k in 0..self.t.n_files {
            if let (Some(p), Some(w)) = (self.part(b, k), self.part(0, k))
                && p.area > top
            {
                (top, shift) = (p.area, p.rt - w.rt);
            }
        }
        shift
    }
}

/// The new rows in the order of the ids: the old row and its band (0 = the whole ion, not split).
fn order(t: &Aligned, split: &BTreeMap<usize, (Vec<[f64; 2]>, Cells)>) -> Vec<(usize, u32)> {
    let mut rows: Vec<(usize, u32, f64)> = Vec::new();
    for r in 0..t.len() {
        match split.get(&r) {
            None => rows.push((r, 0, t.rt[r])),
            Some((_, c)) => rows.extend((1..=c.n).map(|b| (r, b, t.rt[r] + c.shift(b)))),
        }
    }
    let q3 = |r: usize| t.q3.get(r).copied().unwrap_or(0.0);
    crate::sortc::by(&mut rows, |a, b| {
        let mz = t.mz[a.0].total_cmp(&t.mz[b.0]);
        let q3 = q3(a.0).total_cmp(&q3(b.0));
        mz.then(q3).then(a.2.total_cmp(&b.2))
    });
    rows.into_iter().map(|r| (r.0, r.1)).collect()
}

fn answers_of(t: &Aligned, answers: &[Value]) -> Result<Parts> {
    let (got, missing) = by_file(t.n_files, answers)?;
    if got.is_empty() {
        return Ok(Parts::new());
    }
    let mut out = Parts::new();
    for (file, id, at, more) in read(&got, missing)?.rows {
        let n: Vec<f64> = more.iter().filter_map(Value::f64).collect();
        let &[area, height, rt] = n.as_slice() else {
            return Err(bad_answers());
        };
        let p = Part {
            at,
            area,
            height,
            rt,
        };
        out.insert((id, file), p);
    }
    Ok(out)
}

/// The table with one row for each isomer. `req` is `{"z":N,"answers":[...],"parts":[...]}`, the answers of the two readings in the form of `join`; `recipe` and
/// `origin` are those of the table. The block `tp/2`, the kinetic classes and the graph of the proofs are not in the new table: they were made on the old rows.
pub fn split(
    t: &Aligned,
    samples: &[Sample],
    recipe: &str,
    origin: &Origin,
    req: &str,
) -> Result<Split> {
    let v = parse(req.as_bytes()).map_err(|_| bad_answers())?;
    let list = |k: &str| v.get(k).map_or(&[][..], Value::arr);
    let z0 = v.get("z").and_then(Value::f64).unwrap_or(0.0).abs() as u32;
    let parts = answers_of(t, list("parts"))?;
    let (got, missing) = by_file(t.n_files, list("answers"))?;
    let first = read(&got, missing)?;
    let (mut split, mut whole) = (BTreeMap::new(), Vec::new());
    for (row, b) in bands(t, list("answers"))? {
        let n = b.len() as u32;
        let parts = &parts;
        let c = Cells { t, row, n, parts };
        if c.complete() {
            split.insert(row, (b, c));
        } else {
            whole.push(t.id(row));
        }
    }
    let mut out = Aligned::with_capacity(t.n_files, t.len() + split.len());
    let mut ids: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let mut from = Vec::with_capacity(t.len() + split.len());
    for (r, b) in order(t, &split) {
        from.push((r, b));
        match split.get(&r) {
            Some((bands, c)) => {
                c.push(&mut out, b, bands[b as usize - 1]);
                ids.entry(t.id(r)).or_default().push(out.len() as u32);
            }
            None => {
                out.push_row(t, r);
                if t.band.is_empty() && !split.is_empty() {
                    out.band.push([f64::NAN; 2]);
                }
            }
        }
    }
    // Insert directly to avoid a temporary sorted copy in the table WASM.
    let mut old = BTreeMap::new();
    for row in &first.rows {
        old.insert(row.1, row.2);
    }
    let mut found = BTreeMap::new();
    for (i, &(r, b)) in from.iter().enumerate() {
        // a new row is read where it is largest, as every row is
        let row = match b {
            0 => old.get(&t.id(r)).copied(),
            _ => ask_of(&out, i, z0)
                .and_then(|a| parts.get(&(t.id(r) * PLACES + b, a.file)))
                .map(|p| p.at),
        };
        if let Some(row) = row {
            found.insert(out.id(i), row);
        }
    }
    let mut j = Out::default();
    j.raw(",\"split\":{");
    for (n, (id, new)) in ids.iter().enumerate() {
        j.raw(if n > 0 { ",\"" } else { "\"" }).raw(&id.to_string());
        j.raw("\":");
        list_of(&mut j, new);
    }
    j.raw("},\"whole\":");
    list_of(&mut j, &whole);
    Ok(Split {
        doc: document(&out, samples, z0, &first, &found, &j.0),
        table: (!split.is_empty()).then(|| write_table_like(&out, recipe, origin)),
    })
}

fn list_of(j: &mut Out, ids: &[u32]) {
    j.raw("[");
    for (n, id) in ids.iter().enumerate() {
        j.raw(if n > 0 { "," } else { "" }).int(i64::from(*id));
    }
    j.raw("]");
}
