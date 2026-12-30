//! The one document of a `trace xic` run: a trace, a `trace-set/1` or the wide CSV of the answers, with the ions of the opt-in beside each trace.
//! `--n` thins every trace with `trace chrom`'s reduction; the wide CSV keeps the union of the rows each column keeps, so the columns still share
//! their scans and every column keeps its own extremes.

use mzlab_core::error::{Error, Result};

use super::{ions, Job};
use crate::extract;
use crate::trace_cmd::cap::Cap;
use crate::trace_cmd::{self, Answer, Thinning};

/// The wide CSV of several traces that share their scans: `rt_min,xic:<mz>,...`. The cells are the route's number tokens, borrowed and pushed
/// once each (no per-cell allocation: a list of 275 ions over 2400 scans is 660 000 cells).
fn wide_csv(rt: &[&str], docs: &[(String, Vec<&str>)]) -> Result<String> {
    let bad = || Error::new("error.badIndex");
    if docs.is_empty() || docs.iter().any(|(_, v)| v.len() != rt.len()) {
        return Err(bad());
    }
    let header_bytes: usize = 7 + docs.iter().map(|(id, _)| id.len() + 1).sum::<usize>();
    let cells: usize = docs
        .iter()
        .map(|(_, v)| v.iter().map(|c| c.len() + 1).sum::<usize>())
        .sum();
    let rt_bytes: usize = rt.iter().map(|r| r.len() + 1).sum();
    let mut s = String::with_capacity(header_bytes + cells + rt_bytes);
    s.push_str("rt_min");
    for (id, _) in docs {
        s.push(',');
        s.push_str(id);
    }
    s.push('\n');
    for (i, &t) in rt.iter().enumerate() {
        s.push_str(t);
        for (_, vals) in docs {
            s.push(',');
            s.push_str(vals[i]);
        }
        s.push('\n');
    }
    Ok(s)
}

/// Keeps in every column the rows that `reduce_minmax` keeps in any column (they share their scans).
fn thin_columns(rt: &mut Vec<&str>, cols: &mut [(String, Vec<&str>)], n: usize) -> Thinning {
    let before = rt.len();
    let mut keep = vec![false; before];
    let mut y = Vec::with_capacity(before);
    for (_, vals) in cols.iter() {
        y.clear();
        y.extend(vals.iter().map(|v| v.parse().unwrap_or(f64::NAN)));
        for k in mzlab_core::analog::reduce_minmax_indices(vals.len(), &y, n) {
            if let Some(slot) = keep.get_mut(k) {
                *slot = true;
            }
        }
    }
    let compact = |v: &mut Vec<&str>| {
        let mut i = 0;
        v.retain(|_| {
            i += 1;
            keep.get(i - 1).copied().unwrap_or(false)
        });
    };
    compact(rt);
    for (_, vals) in cols.iter_mut() {
        compact(vals);
    }
    (n, before, rt.len())
}

/// Collects the values matching `mask` (or all values when `mask` is `None`).
fn masked<'a>(vals: Vec<&'a str>, mask: Option<&[bool]>, kept: usize) -> Vec<&'a str> {
    let Some(m) = mask else { return vals };
    let mut out = Vec::with_capacity(kept);
    for (v, &k) in vals.into_iter().zip(m) {
        if k {
            out.push(v);
        }
    }
    out
}

/// How the cap is named on the standard error.
fn cap_name(c: Cap) -> &'static str {
    if c == Cap::Default {
        "default cap"
    } else {
        "--n"
    }
}

/// The way out of the default cap, said after the line that reports it.
fn more(c: Cap) -> &'static str {
    if c == Cap::Default {
        "; --whole keeps every point"
    } else {
        ""
    }
}

/// Builds the wide CSV sharing one `rt` column and computing the `--rt` window mask once.
fn assemble_wide_csv(
    j: &Job,
    answers: &[(f64, Answer)],
    split: Option<&ions::Split>,
    id: impl Fn(f64) -> String,
    what: &str,
) -> Result<(String, String)> {
    let bad = || Error::new("error.badIndex");
    let first = answers.first().ok_or_else(bad)?;
    let raw_rt = extract::tokens(&first.1.text, "rt").ok_or_else(bad)?;
    let mask: Option<Vec<bool>> = j.win.map(|(lo, hi)| {
        raw_rt
            .iter()
            .map(|a| a.parse::<f64>().is_ok_and(|v| v >= lo && v <= hi))
            .collect()
    });
    let kept = mask
        .as_ref()
        .map_or(raw_rt.len(), |m| m.iter().filter(|&&k| k).count());
    let mut rt = masked(raw_rt.clone(), mask.as_deref(), kept);
    let mut cols = Vec::with_capacity(answers.len() * (1 + usize::from(split.is_some())));
    let ions_of = |k: usize| split.and_then(|sp| sp.ions[k].as_deref());
    for (k, (mz, a)) in answers.iter().enumerate() {
        let x = extract::tokens(&a.text, "rt").ok_or_else(bad)?;
        if x != raw_rt {
            return Err(bad());
        }
        let y = extract::tokens(&a.text, "y").ok_or_else(bad)?;
        if y.len() != x.len() {
            return Err(bad());
        }
        cols.push((id(*mz), masked(y, mask.as_deref(), kept)));
        if let Some(i) = ions_of(k) {
            if i.len() != x.len() {
                return Err(bad());
            }
            cols.push((
                format!("ions:{}", extract::jnum(*mz)),
                masked(i.to_vec(), mask.as_deref(), kept),
            ));
        }
    }
    let done = j.thin.n().map(|n| thin_columns(&mut rt, &mut cols, n));
    let note = match done {
        Some((n, b, k)) if k < b || !j.thin.quiet_if_whole() => format!(
            "{what}: {} {n} kept {k} of {b} rows, the union of every column's ({} dropped){}\n",
            cap_name(j.thin),
            b - k,
            more(j.thin)
        ),
        _ => String::new(),
    };
    Ok((wide_csv(&rt, &cols)?, note))
}

/// The document and the stderr lines of `--n` (or of the hint a big whole trace gets).
pub(super) fn assemble(
    j: &Job,
    s: &extract::Sample,
    mut answers: Vec<(f64, Answer)>,
    split: Option<&ions::Split>,
) -> Result<(String, String)> {
    let id = |mz: f64| format!("xic:{}", extract::jnum(mz));
    // the ions of trace k, absent without `--ions` or without a factor
    let ions_of = |k: usize| split.and_then(|sp| sp.ions[k].as_deref());
    const WHAT: &str = "trace xic";
    match (answers.len(), j.csv) {
        (1, _) => {
            let (mz, a) = answers.remove(0);
            let (d, done, _) =
                trace_cmd::render_thin(a, s, j.win, j.csv, &id(mz), ions_of(0), j.thin)?;
            Ok((d, trace_cmd::thinning_note(WHAT, j.thin, done)))
        }
        (n, false) => {
            let est: usize = answers
                .iter()
                .map(|(_, a)| a.text.len() + 128)
                .sum::<usize>()
                + 128;
            let mut doc = String::with_capacity(est);
            doc.push_str(&format!(
                "{{\"schema\":\"trace-set/1\",{},\"n_traces\":{n},\"traces\":[",
                trace_cmd::tail(&s.name, s)
            ));
            let (mut kept, mut before) = (0, 0);
            for (k, (mz, a)) in answers.into_iter().enumerate() {
                if k > 0 {
                    doc.push(',');
                }
                let (d, done, b) =
                    trace_cmd::render_thin(a, s, j.win, false, &id(mz), ions_of(k), j.thin)?;
                kept += done.map_or(b, |t| t.2);
                before = before.max(b);
                doc.push_str(&d);
            }
            doc.push_str("]}");
            // one line for the set: the points of every trace together, or the hint when one trace is big
            let note = match j.thin.n() {
                Some(t) if kept < before * n => format!(
                    "{WHAT}: {} {t} kept {kept} of {} points over {n} traces ({} dropped){}\n",
                    cap_name(j.thin),
                    before * n,
                    before * n - kept,
                    more(j.thin)
                ),
                Some(t) if !j.thin.quiet_if_whole() => format!(
                    "{WHAT}: --n {t} kept {kept} of {} points over {n} traces (0 dropped)\n",
                    before * n
                ),
                _ => String::new(),
            };
            Ok((doc, note))
        }
        (_, true) => assemble_wide_csv(j, &answers, split, id, WHAT),
    }
}
