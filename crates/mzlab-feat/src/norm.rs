//! Normalisation of the areas, a view over the aligned table: one factor per file, applied when the cells are read. The `.mzfeat` keeps the areas as
//! they were measured; the method and its parameters are what the `normalize` operation of the `.mzflow` records.
//!
//! A cell counts when its state is not `CELL_ABSENT` and its area is a finite number above zero. Blanks and dark files are not part of the target
//! the factors aim at (they are scaled, but they do not decide the scale).

use mzlab_core::error::{Error, Result};
use mzlab_core::json::{Out, Value};

use crate::aligned::{Aligned, CELL_ABSENT};
use crate::samples::Sample;

pub mod filled;
mod pqn;

/// The internal standard: a row by its `id`, or the row nearest to an ion.
#[derive(Debug, Clone, PartialEq)]
pub enum Reference {
    Id(u32),
    Nearest {
        mz: f64,
        rt: f64,
        ppm: f64,
        rt_tol: f64,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Method {
    None,
    /// Total area of the file.
    Sum,
    /// Median of the areas of the file.
    Median,
    /// Area of one row (the internal standard) in the file.
    Istd(Reference),
    /// Probabilistic quotient normalisation: total area first, then the median quotient against the median profile of the QC files (all files without QC).
    Pqn,
    /// Several standards: each row takes the factor of the standard nearest to it in RT (`nearest.rs`).
    IstdNearest(Vec<Reference>),
    /// Several standards, each named for an RT window `[from, to)` in min; a row outside every window takes the nearest standard (`nearest.rs`).
    IstdWindows(Vec<(Reference, f64, f64)>),
    /// No scaling: the view only lists the rows that could be standards (`norm_propose`), with this least detection rate. The user picks; nothing is applied.
    IstdPropose(f64),
}

pub(crate) fn ref_json(j: &mut Out, r: &Reference) {
    match r {
        Reference::Id(id) => j.raw("{\"id\":").int(i64::from(*id)),
        Reference::Nearest {
            mz,
            rt,
            ppm,
            rt_tol,
        } => j
            .raw("{\"mz\":")
            .num(*mz)
            .raw(",\"rt\":")
            .num(*rt)
            .raw(",\"ppm\":")
            .num(*ppm)
            .raw(",\"rt_tol\":")
            .num(*rt_tol),
    }
    .raw("}");
}

pub(crate) fn ref_from_json(o: &Value) -> Result<Reference> {
    let num = |k: &str| o.get(k).and_then(Value::f64);
    if let Some(id) = num("id") {
        // an id is a whole number that fits a row id: `as u32` would clamp a negative or huge one to a real row
        if !(id.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(&id)) {
            return Err(bad());
        }
        return Ok(Reference::Id(id as u32));
    }
    match (num("mz"), num("rt")) {
        (Some(mz), Some(rt)) => Ok(Reference::Nearest {
            mz,
            rt,
            ppm: num("ppm").unwrap_or(5.0),
            rt_tol: num("rt_tol").unwrap_or(0.2),
        }),
        _ => Err(bad()),
    }
}

pub(crate) fn bad() -> Error {
    Error::new("error.badView")
}

/// Whether the file takes part in the target of the scale.
pub(crate) fn decides(s: &Sample) -> bool {
    !matches!(s.kind.as_str(), "blank" | "dark")
}

/// The area of the cell when the file has a peak there.
pub fn measured(t: &Aligned, row: usize, file: usize) -> Option<f64> {
    let c = row * t.n_files + file;
    let a = t.area[c];
    (t.state[c] != CELL_ABSENT && a.is_finite() && a > 0.0).then_some(a)
}

/// Median by selection: the same one or two middle values as a full sort in `total_cmp` order.
fn median(mut v: Vec<f64>) -> f64 {
    let n = v.len();
    if n == 0 {
        return f64::NAN;
    }
    let (lower, mid, _) = v.select_nth_unstable_by(n / 2, f64::total_cmp);
    if n % 2 == 1 {
        return *mid;
    }
    let below = lower
        .iter()
        .copied()
        .max_by(f64::total_cmp)
        .unwrap_or(f64::NAN);
    (below + *mid) / 2.0
}

fn mean(v: &[f64]) -> f64 {
    if v.is_empty() {
        f64::NAN
    } else {
        v.iter().sum::<f64>() / v.len() as f64
    }
}

/// The row of the standard, or an error naming that there is none.
pub(crate) fn standard(t: &Aligned, r: &Reference) -> Result<usize> {
    match *r {
        Reference::Id(id) => t.row_of_id(id),
        Reference::Nearest {
            mz,
            rt,
            ppm,
            rt_tol,
        } => {
            let tol = mz * ppm * 1e-6;
            // Both offsets count, each in units of its tolerance: a candidate on the edge of the m/z window with the closest RT does not beat the
            // standard on the exact mass a little farther in RT. The first of equal distances wins.
            let scaled = |d: f64, tol: f64| if tol > 0.0 { d / tol } else { 0.0 };
            let dist = |i: usize| {
                let (dm, dr) = (
                    scaled((t.mz[i] - mz).abs(), tol),
                    scaled((t.rt[i] - rt).abs(), rt_tol),
                );
                dm * dm + dr * dr
            };
            (0..t.len())
                .filter(|&i| (t.mz[i] - mz).abs() <= tol && (t.rt[i] - rt).abs() <= rt_tol)
                .min_by(|&a, &b| dist(a).total_cmp(&dist(b)))
        }
    }
    .ok_or_else(|| Error::new("error.normNoStandard"))
}

/// The statistic of every file (NaN where the file has no cell that counts) for a method that reads the whole file.
fn per_file(t: &Aligned, method: &Method, istd: Option<usize>) -> Vec<f64> {
    let cells = |k: usize| (0..t.len()).filter_map(move |r| measured(t, r, k));
    (0..t.n_files)
        .map(|k| match (method, istd) {
            (_, Some(row)) => measured(t, row, k).unwrap_or(f64::NAN),
            (Method::Sum, _) => {
                // streamed in row order, like the sum of the collected cells
                let mut n = 0usize;
                let sum: f64 = cells(k).inspect(|_| n += 1).sum();
                if n > 0 {
                    sum
                } else {
                    f64::NAN
                }
            }
            (Method::Median, _) => median(cells(k).collect()),
            _ => f64::NAN,
        })
        .collect()
}

/// One factor per file: normalised area = area * factor. 1 for every file with `Method::None`; NaN for a file the method cannot scale (no cell that
/// counts, or no peak of the standard).
pub fn factors(t: &Aligned, samples: &[Sample], method: &Method) -> Result<Vec<f64>> {
    if samples.len() != t.n_files {
        return Err(bad());
    }
    if matches!(method, Method::None | Method::IstdPropose(_)) {
        return Ok(vec![1.0; t.n_files]);
    }
    if let Method::IstdNearest(refs) = method {
        return crate::nearest::Nearest::build(t, samples, refs).map(|n| n.per_file());
    }
    if let Method::IstdWindows(w) = method {
        return crate::nearest::Nearest::from_windows(t, samples, w).map(|n| n.per_file());
    }
    let istd = match method {
        Method::Istd(r) => Some(standard(t, r)?),
        _ => None,
    };
    if *method == Method::None {
        return Ok(vec![1.0; t.n_files]);
    }
    if *method == Method::Pqn {
        return Ok(pqn::factors(t, samples, &per_file(t, &Method::Sum, None)));
    }
    let stat = per_file(t, method, istd);
    let counted: Vec<f64> = (0..t.n_files)
        .filter(|&k| decides(&samples[k]) && stat[k].is_finite())
        .map(|k| stat[k])
        .collect();
    let target = match method {
        Method::Sum => mean(&counted),
        _ => median(counted),
    };
    Ok(stat
        .iter()
        .map(|&s| {
            if s.is_finite() && s > 0.0 {
                target / s
            } else {
                f64::NAN
            }
        })
        .collect())
}

/// The normalised area of a cell, `None` where the file has no peak.
pub fn normalised(t: &Aligned, factors: &[f64], row: usize, file: usize) -> Option<f64> {
    measured(t, row, file).map(|a| a * factors[file])
}

impl Method {
    /// The parameters of the `normalize` operation: `{"method":"none"|"sum"|"median"|"pqn"|"istd", "istd":{...}}`.
    pub fn to_json(&self) -> String {
        let mut j = Out::default();
        j.raw("{\"method\":");
        match self {
            Method::None => {
                j.str("none");
            }
            Method::Sum => {
                j.str("sum");
            }
            Method::Median => {
                j.str("median");
            }
            Method::Pqn => {
                j.str("pqn");
            }
            Method::Istd(r) => {
                j.str("istd").raw(",\"istd\":");
                ref_json(&mut j, r);
            }
            Method::IstdPropose(r) => {
                j.str("istd_propose").raw(",\"min_rate\":").num(*r);
            }
            Method::IstdNearest(refs) => {
                j.str("istd_nearest").raw(",\"istd\":[");
                for (i, r) in refs.iter().enumerate() {
                    j.raw(if i > 0 { "," } else { "" });
                    ref_json(&mut j, r);
                }
                j.raw("]");
            }
            Method::IstdWindows(w) => {
                j.str("istd_windows").raw(",\"istd\":[");
                for (i, (r, a, b)) in w.iter().enumerate() {
                    j.raw(if i > 0 { "," } else { "" });
                    ref_json(&mut j, r);
                    j.0.pop();
                    j.raw(",\"from\":").num(*a).raw(",\"to\":").num(*b).raw("}");
                }
                j.raw("]");
            }
        };
        j.raw("}");
        j.0
    }

    pub fn from_json(v: &Value) -> Result<Method> {
        match v.get("method").and_then(Value::str) {
            Some("none") => Ok(Method::None),
            Some("sum") => Ok(Method::Sum),
            Some("median") => Ok(Method::Median),
            Some("pqn") => Ok(Method::Pqn),
            Some("istd") => Ok(Method::Istd(ref_from_json(v.get("istd").ok_or_else(bad)?)?)),
            Some("istd_propose") => match v.get("min_rate").map(Value::f64) {
                None => Ok(Method::IstdPropose(crate::norm_propose::MIN_RATE)),
                Some(Some(r)) if (0.0..=1.0).contains(&r) => Ok(Method::IstdPropose(r)),
                _ => Err(bad()),
            },
            Some("istd_nearest") => match v.get("istd") {
                Some(Value::Arr(a)) if !a.is_empty() => Ok(Method::IstdNearest(
                    a.iter().map(ref_from_json).collect::<Result<_>>()?,
                )),
                _ => Err(bad()),
            },
            Some("istd_windows") => match v.get("istd") {
                Some(Value::Arr(a)) if !a.is_empty() => Ok(Method::IstdWindows(
                    a.iter()
                        .map(|o| {
                            let (from, to) = (
                                o.get("from").and_then(Value::f64),
                                o.get("to").and_then(Value::f64),
                            );
                            match (from, to) {
                                (Some(f), Some(t)) => Ok((ref_from_json(o)?, f, t)),
                                _ => Err(bad()),
                            }
                        })
                        .collect::<Result<_>>()?,
                )),
                _ => Err(bad()),
            },
            _ => Err(bad()),
        }
    }
}

#[cfg(test)]
mod tests;
