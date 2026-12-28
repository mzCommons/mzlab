//! Keep the engine's decisions. Recomputing them from the rounded CSV ratios can reverse a boundary verdict.
use super::super::curve_read::{cell, Csv, Resp};
use super::opt_csv;
use mzlab_core::json::Out;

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

/// A manual table carries the ratio on the qualifier only. Transfer it to the unique empty
/// channel of that precursor in that sample. Never join arbitrary analyte labels or samples.
pub(in crate::run::table) fn pair(rows: &mut [Resp]) {
    for i in 0..rows.len() {
        let r = &rows[i];
        let Some(q1) = r.precursor else { continue };
        if r.ratio.values[0].is_some() {
            continue;
        }
        let peers = rows
            .iter()
            .filter(|p| p.sample == r.sample && p.precursor == Some(q1));
        if peers
            .clone()
            .filter(|p| p.ratio.values[0].is_none())
            .count()
            != 1
        {
            continue;
        }
        // Show the most severe check on the quantifier. All qualifiers retain their own values.
        if let Some(ratio) = peers
            .map(|p| p.ratio)
            .filter(|v| v.values[0].is_some())
            .max_by_key(|v| {
                (
                    v.verdicts.iter().filter(|&&v| v == Some(false)).count(),
                    v.verdicts.contains(&Some(true)),
                )
            })
        {
            rows[i].ratio = ratio;
        }
    }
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
        for (i, s) in self.samples.iter().enumerate() {
            if i > 0 {
                o.raw(",");
            }
            self.ratio(a, s).json(o, s);
        }
        o.raw("]");
    }
}
