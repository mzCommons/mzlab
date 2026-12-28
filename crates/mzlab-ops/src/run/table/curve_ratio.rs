//! Keep the engine's decisions. Recomputing them from the rounded CSV ratios can reverse a boundary verdict.
use super::super::curve_read::{cell, Csv, Resp};
use super::opt_csv;
use mzlab_core::json::Out;
use mzlab_core::manint::{role_rank, same_compound};
use std::collections::HashMap;

#[derive(Clone, Copy, Default)]
pub(in crate::run::table) struct Ratio {
    values: [Option<f64>; 3],
    verdicts: [Option<bool>; 2],
}

impl Ratio {
    pub(in crate::run::table) fn read(csv: &Csv, row: &[String]) -> Self {
        let get = |name| cell(row, csv.col(name));
        let values = ["ion_ratio", "ion_ratio_ref", "ion_ratio_tol"]
            .map(|name| csv.num(get(name)).ok().flatten().filter(|x| *x >= 0.0));
        let mut verdicts = [None; 2];
        if values[0].is_some() && values[1].is_some_and(|x| x > 0.0) {
            verdicts = ["ion_ratio_eu", "ion_ratio_40"].map(|name| match get(name) {
                "pass" => Some(true),
                "fail" => Some(false),
                _ => None,
            });
            if values[2].is_none() {
                verdicts[0] = None;
            }
        }
        Self { values, verdicts }
    }

    fn labels(self) -> [&'static str; 2] {
        self.verdicts.map(|v| match v {
            Some(true) => "pass",
            Some(false) => "fail",
            None => "not checked",
        })
    }

    pub(super) fn csv(self, csv: &mut String) {
        for v in self.values {
            csv.push(',');
            csv.push_str(&opt_csv(v));
        }
        for v in self.labels() {
            csv.push(',');
            csv.push_str(v);
        }
    }

    pub(super) fn json(self, o: &mut Out, sample: &str) {
        o.raw("{\"sample\":").str(sample);
        for (key, value) in ["ion_ratio", "ion_ratio_ref", "ion_ratio_tol"]
            .iter()
            .zip(self.values)
        {
            o.raw(",").str(key).raw(":");
            if let Some(x) = value {
                o.num(x);
            } else {
                o.raw("null");
            }
        }
        let [eu, fixed] = self.labels();
        o.raw(",\"ion_ratio_eu\":")
            .str(eu)
            .raw(",\"ion_ratio_40\":")
            .str(fixed)
            .raw("}");
    }
}

/// The names of the rows of one precursor (Q1) that satisfy `keep`, once each.
fn names_of(rows: &[Resp], keep: impl Fn(&Resp) -> bool) -> Vec<(&str, f64)> {
    let mut out: Vec<(&str, f64)> = Vec::new();
    for r in rows.iter().filter(|r| keep(r)) {
        let Some(q1) = r.precursor else { continue };
        if !out.contains(&(r.analyte.as_str(), q1)) {
            out.push((&r.analyte, q1));
        }
    }
    out
}

/// A manual table carries the ratio on the qualifier only: gives it to the quantifier in the same sample. The quantifier is looked for over the whole
/// table, since a qualifier without a peak in one sample looks like a quantifier there: the only channel of that precursor that never has a ratio, or
/// among several (isomers) the only one whose name says the same compound. In doubt no channel gets it.
pub(in crate::run::table) fn pair(rows: &mut [Resp]) {
    let quals = names_of(rows, |r| r.ratio.values[0].is_some());
    let is_qual = |r: &Resp| quals.iter().any(|q| q.0 == r.analyte);
    let quants = names_of(rows, |r| !is_qual(r) && role_rank(&r.analyte) < 2);
    let quant_of = |qual: &str, q1: f64| {
        let mine = quants.iter().filter(|c| c.1 == q1).map(|c| c.0);
        let mine: Vec<&str> = mine.collect();
        if let [one] = mine[..] {
            return Some(one);
        }
        let mut same = mine.into_iter().filter(|c| same_compound(c, qual));
        same.next().filter(|_| same.next().is_none())
    };
    let pairs: HashMap<&str, &str> = (quals.iter())
        .filter_map(|(qual, q1)| Some((*qual, quant_of(qual, *q1)?)))
        .collect();
    let at: HashMap<(&str, &str), usize> = (rows.iter().enumerate())
        .map(|(i, r)| ((r.analyte.as_str(), r.sample.as_str()), i))
        .collect();
    // Show the most severe check on the quantifier. All qualifiers retain their own values.
    let weight = |v: &Ratio| {
        let fails = v.verdicts.iter().filter(|&&v| v == Some(false)).count();
        (fails, v.verdicts.contains(&Some(true)))
    };
    let mut worst: Vec<Option<Ratio>> = vec![None; rows.len()];
    for r in rows.iter().filter(|r| r.ratio.values[0].is_some()) {
        let quant = pairs.get(r.analyte.as_str());
        let Some(&i) = quant.and_then(|q| at.get(&(*q, r.sample.as_str()))) else {
            continue;
        };
        if worst[i].is_none_or(|w| weight(&r.ratio) >= weight(&w)) {
            worst[i] = Some(r.ratio);
        }
    }
    for (r, w) in rows.iter_mut().zip(worst) {
        r.ratio = w.unwrap_or(r.ratio);
    }
}

/// The ion ratios behind the concentrations of one line: how many concentrations, how many with a verdict, how many outside each band.
#[derive(Clone, Copy, Default)]
pub(super) struct Tally {
    n: i64,
    checked: i64,
    fail: [i64; 2],
}

pub(in crate::run::table) fn precursor(channel: &str) -> Option<f64> {
    channel.split_once('>').and_then(|(q1, q3)| {
        q3.trim().parse::<f64>().ok().filter(|v| v.is_finite())?;
        q1.trim().parse::<f64>().ok().filter(|v| v.is_finite())
    })
}
impl super::Run<'_> {
    pub(super) fn ratio(&self, a: &str, s: &str) -> Ratio {
        self.peak(a, s).map(|p| p.ratio).unwrap_or_default()
    }
    pub(super) fn write_ratios(&self, o: &mut Out, a: &str) {
        o.raw(",\"ion_ratios\":[");
        for (i, s) in self.here().into_iter().enumerate() {
            if i > 0 {
                o.raw(",");
            }
            self.ratio(a, s).json(o, s);
        }
        o.raw("]");
    }

    /// Counts the ion ratio behind a concentration in the range or above it (`note`; under the lowest standard nothing is quantified). One outside
    /// the ±40 % band goes in the log: the concentration stays.
    pub(super) fn count_ratio(&mut self, a: &str, s: &str, role: &str, note: &str) {
        if role == "blank" || !matches!(note, "ok" | "above_range" | "ambiguous_root") {
            return;
        }
        let r = self.ratio(a, s);
        self.tally.n += 1;
        self.tally.checked +=
            r.verdicts.contains(&Some(true)) as i64 | r.verdicts.contains(&Some(false)) as i64;
        for (n, v) in self.tally.fail.iter_mut().zip(r.verdicts) {
            *n += (v == Some(false)) as i64;
        }
        if r.verdicts[1] == Some(false) {
            let [v, of, _] = r.values.map(opt_csv);
            self.note(a, s, "kept", "ion_ratio_failed", &format!("{v} | {of}"));
        }
    }

    /// `ion_ratio` of the checks: `null` for an analyte without a ratio in any sample. Starts the count of the next line.
    pub(super) fn write_tally(&mut self, o: &mut Out, a: &str) {
        let t = std::mem::take(&mut self.tally);
        o.raw(",\"ion_ratio\":");
        let mut mine = self.resp.iter().filter(|r| r.analyte == a);
        if !mine.any(|r| r.ratio.values[0].is_some()) {
            o.raw("null");
            return;
        }
        o.raw("{\"n\":").int(t.n);
        o.raw(",\"checked\":").int(t.checked);
        o.raw(",\"fail_eu\":").int(t.fail[0]);
        o.raw(",\"fail_40\":").int(t.fail[1]).raw("}");
    }
}
