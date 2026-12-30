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
fn wide_csv(docs: &[(String, Vec<(&str, &str)>)]) -> Result<String> {
    let bad = || Error::new("error.badIndex");
    let first = &docs.first().ok_or_else(bad)?.1;
    let mut s = String::from("rt_min");
    for (id, pts) in docs {
        if pts.len() != first.len() || pts.iter().zip(first).any(|(a, b)| a.0 != b.0) {
            return Err(bad());
        }
        s.push(',');
        s.push_str(id);
    }
    s.push('\n');
    let cells: usize = docs
        .iter()
        .map(|(_, p)| p.iter().map(|c| c.1.len() + 1).sum::<usize>())
        .sum();
    s.reserve(cells + first.iter().map(|c| c.0.len() + 1).sum::<usize>());
    for (i, row) in first.iter().enumerate() {
        s.push_str(row.0);
        for (_, pts) in docs {
            s.push(',');
            s.push_str(pts[i].1);
        }
        s.push('\n');
    }
    Ok(s)
}

/// Keeps in every column the rows that `reduce_minmax` keeps in any column (they share their scans).
fn thin_columns(cols: &mut [(String, Vec<(&str, &str)>)], n: usize) -> Thinning {
    let before = cols.first().map_or(0, |c| c.1.len());
    let mut keep = vec![false; before];
    for (_, pts) in cols.iter() {
        let y: Vec<f64> = pts
            .iter()
            .map(|p| p.1.parse().unwrap_or(f64::NAN))
            .collect();
        for k in mzlab_core::analog::reduce_minmax_indices(pts.len(), &y, n) {
            if let Some(slot) = keep.get_mut(k) {
                *slot = true;
            }
        }
    }
    for (_, pts) in cols.iter_mut() {
        let mut i = 0;
        pts.retain(|_| {
            i += 1;
            keep.get(i - 1).copied().unwrap_or(false)
        });
    }
    (n, before, keep.iter().filter(|&&k| k).count())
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
            let mut doc = format!(
                "{{\"schema\":\"trace-set/1\",{},\"n_traces\":{n},\"traces\":[",
                trace_cmd::tail(&s.name, s)
            );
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
        (_, true) => {
            let mut cols = Vec::new();
            for (k, (mz, a)) in answers.iter().enumerate() {
                let x = extract::tokens(&a.text, "rt").ok_or(Error::new("error.badIndex"))?;
                let y = extract::tokens(&a.text, "y").ok_or(Error::new("error.badIndex"))?;
                cols.push((id(*mz), extract::pairs(&x, &y, j.win)));
                if let Some(i) = ions_of(k) {
                    if i.len() != x.len() {
                        return Err(Error::new("error.badIndex"));
                    }
                    cols.push((
                        format!("ions:{}", extract::jnum(*mz)),
                        extract::pairs(&x, i, j.win),
                    ));
                }
            }
            let done = j.thin.n().map(|n| thin_columns(&mut cols, n));
            let note = match done {
                Some((n, b, k)) if k < b || !j.thin.quiet_if_whole() => format!(
                    "{WHAT}: {} {n} kept {k} of {b} rows, the union of every column's ({} dropped){}\n",
                    cap_name(j.thin),
                    b - k,
                    more(j.thin)
                ),
                _ => String::new(),
            };
            Ok((wide_csv(&cols)?, note))
        }
    }
}
