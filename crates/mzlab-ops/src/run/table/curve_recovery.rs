//! Recovery of `quant.curve@1`: a `spike` sample is a matrix sample with a known added concentration, and `unspiked` names the same matrix without it.
//! Both are read on the same line: recovery = (found in the spike − found unspiked) / added, in the injected solution. Numbers only, no verdict;
//! a spike that cannot be compared is logged with the reason and counts in `n` only.

use mzlab_core::json::Value;

use super::super::quant::param;
use super::checks::{cv, mean, same};
use super::*;

/// What one spike gives: the added concentration in the unit of the line, both amounts found and the recovery.
struct Spike<'a> {
    sample: &'a str,
    added: f64,
    found: Option<f64>,
    unspiked: Option<f64>,
    pct: Option<f64>,
    outside: bool,
}

type Line<'f> = (Option<&'f Fit>, (f64, f64));

impl<'a> Run<'a> {
    /// The concentration of a sample on the line, in the injected solution, or why there is none.
    fn found(
        &self,
        (a, istd): (&str, Option<&str>),
        s: &str,
        (f, range): Line,
    ) -> std::result::Result<f64, &'static str> {
        let y = self.response(a, istd, s).2;
        let f = f.ok_or("no_curve")?;
        f.inverse_on(y?, range.0, range.1).ok_or("no_root")
    }

    /// The mean of the matrix samples a spike names. A sample without a peak (`absent`) holds nothing: zero.
    fn matrix(
        &self,
        (a, istd): (&str, Option<&str>),
        t: &Std,
        line: Line,
    ) -> std::result::Result<f64, &'static str> {
        let mut got = Vec::new();
        for name in t
            .unspiked
            .split('|')
            .map(str::trim)
            .filter(|n| !n.is_empty())
        {
            let u = *(self.samples.iter().find(|u| **u == name)).ok_or("unspiked_not_found")?;
            if self.batch.is_some_and(|b| self.batch_of(u) != b) {
                return Err("unspiked_in_another_batch");
            }
            if !same(self.info(a, u).dilution, t.dilution) {
                return Err("unspiked_dilution_differs");
            }
            if self.set.user_excluded(a, u).is_some() {
                continue;
            }
            match self.found((a, istd), u, line) {
                Ok(v) => got.push(v),
                Err("no_response") if self.value(a, u).0 == "absent" => got.push(0.0),
                Err(why) => return Err(why),
            }
        }
        mean(&got).ok_or("unspiked_excluded")
    }

    fn spike(
        &mut self,
        (a, istd): (&str, Option<&str>),
        s: &'a str,
        unit: &str,
        line: Line,
    ) -> Option<Spike<'a>> {
        let t = self.info(a, s);
        let added = t.conc.and_then(|c| nominal(c, &t.unit, unit));
        let Some(added) = added else {
            self.note(a, s, "skipped", "no_recovery", "unit_differs");
            return None;
        };
        let mut out = Spike {
            sample: s,
            added,
            found: None,
            unspiked: None,
            pct: None,
            outside: false,
        };
        if self.set.user_excluded(a, s).is_some() {
            return Some(out);
        }
        let (found, base) = (
            self.found((a, istd), s, line),
            self.matrix((a, istd), t, line),
        );
        (out.found, out.unspiked) = (found.ok(), base.ok());
        match (found, base) {
            (Ok(v), Ok(u)) => {
                out.pct = Some(100.0 * (v - u) / added);
                out.outside = v < line.1 .0 || v > line.1 .1;
                if out.outside {
                    self.note(a, s, "kept", "spike_outside_range", &format!("{v}"));
                }
            }
            (Err(why), _) | (_, Err(why)) => self.note(a, s, "skipped", "no_recovery", why),
        }
        Some(out)
    }

    /// `recovery`: the spikes of a line by added concentration, from the lowest. Absent without any spike.
    pub(super) fn write_recovery(
        &mut self,
        o: &mut Out,
        who: (&str, Option<&str>),
        unit: &str,
        line: Line,
    ) {
        let here = self.here();
        let spikes: Vec<&'a str> = (here.into_iter())
            .filter(|s| self.info(who.0, s).role == "spike")
            .collect();
        if spikes.is_empty() {
            return;
        }
        let all: Vec<Spike> = (spikes.into_iter())
            .filter_map(|s| self.spike(who, s, unit, line))
            .collect();
        let mut levels: Vec<f64> = Vec::new();
        for s in &all {
            if !levels.iter().any(|x| same(*x, s.added)) {
                levels.push(s.added);
            }
        }
        levels.sort_by(f64::total_cmp);
        o.raw(",\"recovery\":[");
        for (k, x) in levels.into_iter().enumerate() {
            let mine: Vec<&Spike> = all.iter().filter(|s| same(s.added, x)).collect();
            let got: Vec<f64> = mine.iter().filter_map(|s| s.pct).collect();
            o.raw(if k > 0 { ",{\"x\":" } else { "{\"x\":" }).num(x);
            o.raw(",\"n\":").int(mine.len() as i64);
            o.raw(",\"measured\":").int(got.len() as i64);
            o.raw(",\"mean_pct\":").opt(mean(&got));
            o.raw(",\"cv_pct\":").opt(cv(&got));
            o.raw(",\"samples\":[");
            for (i, s) in mine.iter().enumerate() {
                o.raw(if i > 0 {
                    ",{\"sample\":"
                } else {
                    "{\"sample\":"
                })
                .str(s.sample);
                o.raw(",\"found\":").opt(s.found);
                o.raw(",\"unspiked\":").opt(s.unspiked);
                o.raw(",\"pct\":").opt(s.pct);
                o.raw(",\"outside_range\":")
                    .raw(if s.outside { "true" } else { "false" })
                    .raw("}");
            }
            o.raw("]}");
        }
        o.raw("]");
    }
}

/// `spikes`: `[sample, added amount, unspiked]` rows, for a table that cannot hold the role (the sample table of the Data view); a list, or its JSON as text.
pub(in super::super) fn spikes(params: &[(String, Value)]) -> Result<Vec<(String, f64, String)>> {
    let bad = || bad_param("spikes", "expected [sample, added amount, unspiked] rows");
    let value = match param(params, "spikes") {
        None => return Ok(Vec::new()),
        Some(Value::Str(s)) if s.trim().is_empty() => return Ok(Vec::new()),
        Some(Value::Str(s)) => mzlab_core::json::parse(s.as_bytes()).map_err(|_| bad())?,
        Some(v) => v.clone(),
    };
    let Value::Arr(rows) = value else {
        return Err(bad());
    };
    rows.iter()
        .map(|row| match row.arr() {
            [Value::Str(s), added, Value::Str(u)] if !s.is_empty() && !u.trim().is_empty() => {
                let added = added.f64().filter(|a| *a > 0.0 && a.is_finite());
                Ok((s.clone(), added.ok_or_else(bad)?, u.clone()))
            }
            _ => Err(bad()),
        })
        .collect()
}

/// The samples of `spikes` become `spike` rows of the standards, whatever role they had but `standard`: a line never loses a point unseen.
pub(super) fn apply_spikes(set: &Settings, stds: &mut Vec<Std>) -> Result<()> {
    for (sample, added, unspiked) in &set.spikes {
        if stds
            .iter()
            .any(|t| t.sample == *sample && t.role == "standard")
        {
            return Err(bad_param("spikes", sample));
        }
        if !stds.iter().any(|t| t.sample == *sample) {
            stds.push(Std::unlisted(sample));
        }
        for t in stds.iter_mut().filter(|t| t.sample == *sample) {
            t.role = "spike";
            t.conc = Some(*added);
            t.unit = String::new();
            t.unspiked.clone_from(unspiked);
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "curve_recovery_tests.rs"]
mod tests;
