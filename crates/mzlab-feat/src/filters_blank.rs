//! Options of the blank rule and of the QC CV rule of the filters (`bianco`, `qc_cv_max`): the quantity compared, the blank statistic, the scope of
//! the comparison, the subtraction of the blank and the CV that counts the files without a peak as 0. With every option off the rules are the plain
//! `Rule::Blank` and `Rule::QcCv`; `filters` and `view` use this module.

use mzlab_core::error::Result;
use mzlab_core::json::{Out, Value};

use crate::aligned::{Aligned, CELL_DETECTED, CELL_NA, CELL_TARGETED};
use crate::norm::{bad, measured};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quantity {
    Area,
    Height,
    /// Area times the factor of its file (needs the factors of the view).
    NormArea,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stat {
    /// Mean over the blank files; a file without a peak counts as 0, one that did not measure the row is left out.
    Mean,
    /// Largest value over the blank files.
    Max,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// The row is judged once, by its best sample value.
    MaxFeature,
    /// The row is kept only if every sample file with a peak reaches the threshold.
    EachFeature,
}

/// Which blank files a sample file is compared with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Matching {
    /// All the blank files (one level for every sample).
    All,
    /// Only the blanks of the same batch; a sample with none falls back to all blanks.
    Batch,
    /// Only the blanks of the same matrix; the same fallback.
    Matrix,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlankOpts {
    pub quantity: Quantity,
    pub stat: Stat,
    pub scope: Scope,
    /// The view shows `max(0, value - blank)` for the files that are not blanks (needs `Area` or `NormArea`).
    pub subtract: bool,
    pub matching: Matching,
    /// The internal-standard row of the view's normalisation passes the rule (it is spiked in the blanks too).
    pub keep_istd: bool,
    /// Only the blank cells the detection found count as blank level; a gap-filled or absent blank cell counts as 0 (the semantics of mzmine).
    pub detected_only: bool,
}

impl Default for BlankOpts {
    fn default() -> Self {
        BlankOpts {
            quantity: Quantity::Area,
            stat: Stat::Mean,
            scope: Scope::MaxFeature,
            subtract: false,
            matching: Matching::All,
            keep_istd: false,
            detected_only: false,
        }
    }
}

pub(crate) fn value(
    t: &Aligned,
    factors: Option<&[f64]>,
    q: Quantity,
    row: usize,
    k: usize,
) -> Result<Option<f64>> {
    let Some(a) = measured(t, row, k) else {
        return Ok(None);
    };
    Ok(match q {
        Quantity::Area => Some(a),
        Quantity::Height => Some(f64::from(t.height[row * t.n_files + k])),
        Quantity::NormArea => {
            let f = factors.ok_or_else(bad)?[k];
            f.is_finite().then_some(a * f)
        }
    })
}

/// Whether file `k` measured the row at all: a run that ended before it (`CELL_NA`) says neither "present" nor "absent".
pub(crate) fn covers(t: &Aligned, row: usize, k: usize) -> bool {
    t.state[row * t.n_files + k] != CELL_NA
}

/// Whether file `k` has no normalisation factor and so cannot give a `NormArea` value.
pub(crate) fn unscaled(o: &BlankOpts, factors: Option<&[f64]>, k: usize) -> bool {
    o.quantity == Quantity::NormArea && factors.is_some_and(|f| !f[k].is_finite())
}

/// The blank level of a row in the quantity of `o` (0 with no blank file).
pub fn blank_level(
    t: &Aligned,
    factors: Option<&[f64]>,
    o: &BlankOpts,
    row: usize,
    blank: &[usize],
) -> Result<f64> {
    let mut v = Vec::with_capacity(blank.len());
    for &k in blank {
        // a blank file without a factor has no level in this quantity: it is left out, not counted as a clean 0
        // and so is a blank that did not measure the row (a run that ended before it)
        if unscaled(o, factors, k) || !covers(t, row, k) {
            continue;
        }
        let seen = !o.detected_only
            || matches!(t.state[row * t.n_files + k], CELL_DETECTED | CELL_TARGETED);
        let x = if seen {
            value(t, factors, o.quantity, row, k)?
        } else {
            None
        };
        v.push(x.unwrap_or(0.0));
    }
    Ok(match o.stat {
        Stat::Mean if !v.is_empty() => v.iter().sum::<f64>() / v.len() as f64,
        Stat::Max => v.iter().copied().fold(0.0, f64::max),
        Stat::Mean => 0.0,
    })
}

/// Whether the row clears `fold` times its blank (comparison `>=`); `fold` is at least 1.
pub fn passes(
    t: &Aligned,
    factors: Option<&[f64]>,
    o: &BlankOpts,
    fold: f64,
    row: usize,
    (samples, blank): (&[usize], &[usize]),
) -> Result<bool> {
    let limit = fold.max(1.0) * blank_level(t, factors, o, row, blank)?;
    let mut vals = Vec::with_capacity(samples.len());
    for &k in samples {
        if let Some(x) = value(t, factors, o.quantity, row, k)? {
            vals.push(x);
        }
    }
    Ok(match o.scope {
        Scope::MaxFeature => vals.iter().copied().fold(0.0, f64::max) >= limit,
        Scope::EachFeature => {
            vals.iter().all(|&x| x >= limit) && (!vals.is_empty() || limit <= 0.0)
        }
    })
}

/// Per-file labels of the series (batch, matrix, series, group) that the matched blank rule and the replicate rule read; empty when no rule needs them. They travel in
/// the spec of the view (`labels`), so the digest covers them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Labels {
    pub batch: Vec<String>,
    pub matrix: Vec<String>,
    pub series: Vec<String>,
    pub group: Vec<String>,
}

impl Labels {
    pub fn is_empty(&self) -> bool {
        self.batch.is_empty()
            && self.matrix.is_empty()
            && self.series.is_empty()
            && self.group.is_empty()
    }

    fn of(list: &[String], k: usize) -> &str {
        list.get(k).map_or("", String::as_str)
    }

    pub fn series_of(&self, k: usize) -> &str {
        Self::of(&self.series, k)
    }

    pub fn group_of(&self, k: usize) -> &str {
        Self::of(&self.group, k)
    }

    pub fn to_json(&self) -> String {
        let mut j = Out::default();
        j.raw("{");
        for (i, (key, list)) in [
            ("batch", &self.batch),
            ("matrix", &self.matrix),
            ("series", &self.series),
            ("group", &self.group),
        ]
        .into_iter()
        .enumerate()
        {
            j.raw(if i > 0 { "," } else { "" }).str(key).raw(":[");
            for (n, x) in list.iter().enumerate() {
                j.raw(if n > 0 { "," } else { "" }).str(x);
            }
            j.raw("]");
        }
        j.raw("}");
        j.0
    }

    /// The `labels` object; every list is empty or has one entry per file.
    pub fn from_json(v: &Value, n_files: usize) -> Result<Labels> {
        let list = |k: &str| -> Result<Vec<String>> {
            let Some(a) = v.get(k) else {
                return Ok(Vec::new());
            };
            let out: Vec<String> = a
                .arr()
                .iter()
                .map(|x| x.str().map(str::to_string).ok_or_else(bad))
                .collect::<Result<_>>()?;
            if !out.is_empty() && out.len() != n_files {
                return Err(bad());
            }
            Ok(out)
        };
        Ok(Labels {
            batch: list("batch")?,
            matrix: list("matrix")?,
            series: list("series")?,
            group: list("group")?,
        })
    }
}

/// The sample files that share one set of blank files, and that set.
pub type Group = (Vec<usize>, Vec<usize>);

/// The comparison groups of a blank rule: with `Matching::All` one group of all `samples` and all `blank` files; else the samples of each batch (or matrix)
/// with the blanks that carry the same label. A sample with no label or no blank of its label joins the last group, with all the blanks. The second value
/// is true per file (sized `n_files`) for the samples that took that fallback.
pub fn blank_groups(
    m: Matching,
    labels: &Labels,
    samples: &[usize],
    blank: &[usize],
    n_files: usize,
) -> (Vec<Group>, Vec<bool>) {
    let list = match m {
        Matching::All => {
            return (
                vec![(samples.to_vec(), blank.to_vec())],
                vec![false; n_files],
            )
        }
        Matching::Batch => &labels.batch,
        Matching::Matrix => &labels.matrix,
    };
    let label = |k: usize| Labels::of(list, k);
    let mut groups: Vec<(String, Group)> = Vec::new();
    let mut fallback = vec![false; n_files];
    let mut rest: Vec<usize> = Vec::new();
    for &k in samples {
        let key = label(k);
        let mine: Vec<usize> = blank.iter().copied().filter(|&b| label(b) == key).collect();
        if key.is_empty() || mine.is_empty() {
            fallback[k] = true;
            rest.push(k);
        } else if let Some(g) = groups.iter_mut().find(|(g, _)| g == key) {
            g.1 .0.push(k);
        } else {
            groups.push((key.to_string(), (vec![k], mine)));
        }
    }
    let mut out: Vec<Group> = groups.into_iter().map(|(_, g)| g).collect();
    if !rest.is_empty() {
        out.push((rest, blank.to_vec()));
    }
    (out, fallback)
}

/// `passes` over several comparison groups: a row is kept when a group with a peak clears its own limit (`MaxFeature`) or when every sample with a peak clears the limit
/// of its group (`EachFeature`). With one group it is `passes`.
pub fn passes_groups(
    t: &Aligned,
    factors: Option<&[f64]>,
    o: &BlankOpts,
    fold: f64,
    row: usize,
    groups: &[Group],
) -> Result<bool> {
    if let [(s, b)] = groups {
        return passes(t, factors, o, fold, row, (s, b));
    }
    let mut any = false;
    let mut seen = false;
    let mut all = true;
    let mut limits_zero = true;
    for (s, b) in groups {
        let limit = fold.max(1.0) * blank_level(t, factors, o, row, b)?;
        limits_zero &= limit <= 0.0;
        let mut top: Option<f64> = None;
        for &k in s {
            if let Some(x) = value(t, factors, o.quantity, row, k)? {
                seen = true;
                top = Some(top.map_or(x, |m| m.max(x)));
                all &= x >= limit;
            }
        }
        any |= top.is_some_and(|m| m >= limit);
    }
    Ok(match o.scope {
        Scope::MaxFeature => any || (!seen && limits_zero),
        Scope::EachFeature => all && (seen || limits_zero),
    })
}

pub use crate::blank_subtract::{evidence, subtraction, Subtraction};

/// CV (%) of the areas of `row` over the QC files with the files without a peak counted as 0: sample standard deviation over the mean. A QC file that
/// did not measure the row (`CELL_NA`) is left out, never a 0. `None` (an empty cell, never 0) with fewer than 2 QC files or a mean that is not positive.
pub fn qc_cv_percent(t: &Aligned, row: usize, qc: &[usize]) -> Option<f64> {
    let a: Vec<f64> = qc
        .iter()
        .filter(|&&k| covers(t, row, k))
        .map(|&k| measured(t, row, k).unwrap_or(0.0))
        .collect();
    crate::qc_rsd::cv_percent(&a)
}

const QUANTITY: [(&str, Quantity); 3] = [
    ("area", Quantity::Area),
    ("height", Quantity::Height),
    ("norm_area", Quantity::NormArea),
];
const STAT: [(&str, Stat); 2] = [("mean", Stat::Mean), ("max", Stat::Max)];
const MATCHING: [(&str, Matching); 3] = [
    ("all", Matching::All),
    ("batch", Matching::Batch),
    ("matrix", Matching::Matrix),
];
const SCOPE: [(&str, Scope); 2] = [("max", Scope::MaxFeature), ("each", Scope::EachFeature)];

fn name<T: PartialEq + Copy>(table: &[(&'static str, T)], x: T) -> &'static str {
    table.iter().find(|(_, v)| *v == x).map_or("", |(n, _)| n)
}

fn pick<T: Copy>(table: &[(&str, T)], v: &Value, key: &str, default: T) -> Result<T> {
    match v.get(key) {
        None => Ok(default),
        Some(s) => table
            .iter()
            .find(|(n, _)| s.str() == Some(*n))
            .map(|(_, x)| *x)
            .ok_or_else(bad),
    }
}

/// The fields of the options after `value`, all of them.
pub fn write_json(j: &mut Out, o: &BlankOpts) {
    j.raw(",\"quantity\":")
        .str(name(&QUANTITY, o.quantity))
        .raw(",\"statistic\":")
        .str(name(&STAT, o.stat))
        .raw(",\"scope\":")
        .str(name(&SCOPE, o.scope));
    j.raw(if o.subtract {
        ",\"subtract\":true"
    } else {
        ",\"subtract\":false"
    });
    if o.matching != Matching::All {
        j.raw(",\"matching\":").str(name(&MATCHING, o.matching));
    }
    if o.keep_istd {
        j.raw(",\"istd_exempt\":true");
    }
    if o.detected_only {
        j.raw(",\"blank_cells\":\"detected\"");
    }
}

/// The options of a `bianco` rule (absent fields keep the defaults).
pub fn read_json(v: &Value) -> Result<BlankOpts> {
    let d = BlankOpts::default();
    Ok(BlankOpts {
        quantity: pick(&QUANTITY, v, "quantity", d.quantity)?,
        stat: pick(&STAT, v, "statistic", d.stat)?,
        scope: pick(&SCOPE, v, "scope", d.scope)?,
        subtract: v
            .get("subtract")
            .map_or(Ok(false), |b| b.bool().ok_or_else(bad))?,
        matching: pick(&MATCHING, v, "matching", d.matching)?,
        keep_istd: v
            .get("istd_exempt")
            .map_or(Ok(false), |b| b.bool().ok_or_else(bad))?,
        detected_only: match v.get("blank_cells").map(Value::str) {
            None => false,
            Some(Some("detected")) => true,
            Some(Some("all")) => false,
            Some(_) => return Err(bad()),
        },
    })
}
