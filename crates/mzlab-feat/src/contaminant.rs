//! Flags the ions of an inclusion list that also appear in the blanks of a feature table, before an acquisition slot is spent on them. Each ion is matched to
//! the nearest table row (m/z within the tolerance, RT inside the list window); the flag is the blank fold of that row (best sample area over the mean blank
//! area, the quantities of the blank filter), judged against a threshold. Nothing is removed: the verdict, the numbers and the rule go in the row.

use mzlab_core::error::{Error, Result};
use mzlab_core::json::Value;

use crate::aligned::Aligned;
use crate::blank_fold::roles;
use crate::filters_blank::{blank_level, covers, BlankOpts};
use crate::norm::measured;
use crate::recipe::is_unit_text;
use crate::store_read::{origin_from_meta, read_table_from, Slice};

/// Default blank fold: an ion whose best sample area is under this many times its blank level is a contaminant.
pub const DEFAULT_FOLD: f64 = 3.0;
/// Default match tolerance of a high-resolution table (ppm) and of a unit-resolution one (Da).
const AUTO_PPM: f64 = 10.0;
const AUTO_DA: f64 = 0.5;

/// What the table says about one ion: `flag` is `yes`, `no` or `unknown`; `fold` and `blank` are empty/0 when the table gives none.
#[derive(Debug, Clone, PartialEq)]
pub struct Evidence {
    pub flag: &'static str,
    pub fold: Option<f64>,
    pub blank: f64,
    pub rule: String,
}

/// The table with its blank and sample files, the threshold and the m/z tolerance (positive = ppm, negative = Da).
pub struct Check {
    t: Aligned,
    blank: Vec<usize>,
    sample: Vec<usize>,
    fold: f64,
    tol: f64,
}

impl Check {
    /// `table` is a `.mzfeat`, `samples` its `samples/1`; `tol` 0 = automatic (10 ppm, or 0.5 Da for a unit-resolution table), negative = Da.
    pub fn new(table: &[u8], samples: &[u8], fold: f64, tol: f64) -> Result<Check> {
        let (t, meta) = read_table_from(&mut Slice(table), table.len() as u64)?;
        let bad = || Error::new("error.badSamples");
        let inputs = crate::samples::inputs_in(origin_from_meta(&meta), samples);
        if inputs.len() != t.n_files {
            return Err(bad());
        }
        // the role of a column is the one of the file it holds, never the one at its position in the document
        let (blank, sample, _) = roles(samples, &inputs)?;
        let unit = meta
            .get("recipe")
            .and_then(Value::str)
            .is_some_and(is_unit_text);
        let tol = if tol == 0.0 {
            if unit {
                -AUTO_DA
            } else {
                AUTO_PPM
            }
        } else {
            tol
        };
        Ok(Check {
            t,
            blank,
            sample,
            fold: fold.max(1.0),
            tol,
        })
    }

    fn near(&self, row: usize, mz: f64) -> bool {
        let d = (self.t.mz[row] - mz).abs();
        d <= if self.tol < 0.0 {
            -self.tol
        } else {
            mz * self.tol * 1e-6
        }
    }

    /// The verdict for the ion `mz` expected between `rt0` and `rt1` minutes.
    pub fn judge(&self, mz: f64, rt0: f64, rt1: f64) -> Evidence {
        let unit = if self.tol < 0.0 { "Da" } else { "ppm" };
        let how = format!(
            "blank_fold<{} mean blank area +-{} {unit}",
            self.fold,
            self.tol.abs()
        );
        let row = (0..self.t.len())
            .filter(|&r| self.near(r, mz) && self.t.rt[r] >= rt0 && self.t.rt[r] <= rt1)
            .min_by(|&a, &b| {
                (self.t.mz[a] - mz)
                    .abs()
                    .total_cmp(&(self.t.mz[b] - mz).abs())
            });
        let unknown = |why: &str| Evidence {
            flag: "unknown",
            fold: None,
            blank: 0.0,
            rule: format!("{why}; {how}"),
        };
        let Some(row) = row else {
            return unknown("no table row");
        };
        if self.blank.is_empty() {
            return unknown("no blank file");
        }
        if !self.blank.iter().any(|&k| covers(&self.t, row, k)) {
            return unknown("no blank file measured the row");
        }
        let level =
            blank_level(&self.t, None, &BlankOpts::default(), row, &self.blank).unwrap_or(0.0);
        let best = self
            .sample
            .iter()
            .filter_map(|&k| measured(&self.t, row, k))
            .fold(0.0, f64::max);
        let id = self.t.id(row);
        if level <= 0.0 {
            return Evidence {
                flag: "no",
                fold: None,
                blank: 0.0,
                rule: format!("row {id} not in blanks; {how}"),
            };
        }
        let fold = best / level;
        let flag = if fold < self.fold { "yes" } else { "no" };
        Evidence {
            flag,
            fold: Some(fold),
            blank: level,
            rule: format!("row {id}; {how}"),
        }
    }
}

/// A target list (the CSV of `quant union` / `features.union`: `id,mz,rt_min,rt_max,...`, comma separated) with the contaminant columns of the inclusion list
/// at the end of every row, judged on the window of the row; no row is removed and every other byte is kept. A list without a number in `mz`, `rt_min` or
/// `rt_max` is `err.union.table`.
pub fn flag_targets(csv: &str, check: &Check) -> Result<String> {
    use crate::export_inclusion::{flag_columns, FLAG_HEADER};
    use crate::lists::csv::split;
    let bad = |row: usize, detail: &str| {
        Error::new("err.union.table")
            .with("table", "targets")
            .with("row", row.to_string())
            .with("detail", detail)
    };
    let mut lines = csv.lines();
    let header = lines.next().unwrap_or("");
    let names = split(header, ',');
    let col = |k: &str| {
        names
            .iter()
            .position(|n| n == k)
            .ok_or_else(|| bad(1, &format!("no column {k}")))
    };
    let at = [col("mz")?, col("rt_min")?, col("rt_max")?];
    let mut out = format!("{header},{FLAG_HEADER}");
    for (i, l) in lines.enumerate() {
        let cells = split(l, ',');
        let mut v = [0.0; 3];
        for (k, &c) in at.iter().enumerate() {
            v[k] = cells
                .get(c)
                .and_then(|x| x.parse::<f64>().ok())
                .ok_or_else(|| bad(i + 2, &format!("{} is not a number", names[c])))?;
        }
        out.push('\n');
        out.push_str(l);
        out.push_str(&flag_columns(&check.judge(v[0], v[1], v[2])));
    }
    if csv.ends_with('\n') {
        out.push('\n');
    }
    Ok(out)
}

/// `flag_targets` with the check built from the `.mzfeat` of the blanks, its `samples/1`, the fold and the tolerance (the parameters `blank_fold`, `blank_tol`).
/// A samples file that is not JSON is `error.badSamples`, as one of another schema is.
pub fn flag_list(csv: &str, table: &[u8], samples: &[u8], fold: f64, tol: f64) -> Result<String> {
    if mzlab_core::json::parse(samples).is_err() {
        return Err(Error::new("error.badSamples"));
    }
    flag_targets(csv, &Check::new(table, samples, fold, tol)?)
}
