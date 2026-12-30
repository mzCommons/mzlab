//! `formula.ms2` with `by_feature`: the `formulas/1` of `formula.ms1` again, each feature that has an MS2 spectrum with its candidates in the order of the joint
//! score. A feature without a spectrum is written as it came, so the result is one list per feature whatever the files hold (#9433).

use mzlab_core::error::Result;
use mzlab_core::json::{self, round, write_value, Out, Value};
use mzlab_lib::flowmatch::{read_spectra, Named};
use mzlab_lib::spec::Spectrum;

use super::bottom_up;
use super::rank::{scores, Evidence};
use super::reliability::first_right;
use super::{explained, Cand, ReviewSettings};
use crate::attributio::review::explain::prep_ms2;
use crate::sortc::SortC;

/// Extra room on the mass error of the ion: the candidate already passed the tolerance of `formula.ms1`.
const ION_MARGIN: f64 = 0.5;

/// The most intense spectrum of each feature id (`SPECTRUMID` of `spectra.ms2` with a table).
fn best_spectra(spectra: Vec<Spectrum>) -> Vec<(String, Spectrum)> {
    let total = |s: &Spectrum| s.it.iter().sum::<f64>();
    let mut best: Vec<(String, f64, Spectrum)> = Vec::new();
    let mut at = std::collections::HashMap::new();
    for s in spectra {
        let (id, sum) = (s.meta.accession.clone(), total(&s));
        match at.get(&id) {
            Some(&k) => {
                let (_, old, _): &(String, f64, Spectrum) = &best[k];
                if sum > *old {
                    best[k] = (id, sum, s);
                }
            }
            None => {
                at.insert(id.clone(), best.len());
                best.push((id, sum, s));
            }
        }
    }
    best.into_iter().map(|(id, _, s)| (id, s)).collect()
}

fn set(obj: &mut Value, key: &str, v: Value) {
    if let Value::Obj(o) = obj {
        match o.iter_mut().find(|(k, _)| k == key) {
            Some(slot) => slot.1 = v,
            None => o.push((key.to_string(), v)),
        }
    }
}

fn entry<'a>(obj: &'a mut Value, key: &str) -> Option<&'a mut Value> {
    match obj {
        Value::Obj(o) => o.iter_mut().find(|(k, _)| k == key).map(|(_, v)| v),
        _ => None,
    }
}

/// The candidates of one feature scored on its spectrum: (index in the old list, score, peaks explained), best first; radicals stay after the others.
fn order_of(
    alg: &str,
    s: &ReviewSettings,
    mz: f64,
    sp: &Spectrum,
    old: &[Value],
) -> Option<Vec<(usize, f64, usize)>> {
    let pol = if sp.pol < 0 { "NEG" } else { "POS" };
    let (m, y, _) = prep_ms2(&sp.mz, &sp.it, mz, s.rel_min);
    if m.is_empty() {
        return None;
    }
    let cands: Vec<Cand> = old.iter().map(Cand::of).collect();
    let mut found = Vec::with_capacity(cands.len());
    let mut evidence = Vec::with_capacity(cands.len());
    for (k, c) in cands.iter().enumerate() {
        let mut own = s.clone();
        let off = old[k].get("error_ppm").and_then(Value::f64).unwrap_or(0.0);
        own.ppm_ion = own.ppm_ion.max(off.abs() + ION_MARGIN);
        let x = explained(alg, c, mz, pol, (&m, &y), &own);
        found.push((k, x.as_ref().map_or(0, |x| x.frags.len())));
        evidence.push(Evidence {
            fit: x.as_ref().map_or(0.0, |x| x.fit),
            decoy: x.as_ref().and_then(|x| x.decoy).unwrap_or(0.0),
            ms1: c.ms1,
        });
    }
    let mut order: Vec<(usize, f64, usize)> = found
        .into_iter()
        .zip(scores(&evidence, m.len()))
        .map(|((k, n), score)| (k, score, n))
        .collect();
    order.sortc_by(|a, b| {
        cands[a.0]
            .radical
            .cmp(&cands[b.0].radical)
            .then(b.1.total_cmp(&a.1))
            .then(a.0.cmp(&b.0))
    });
    Some(order)
}

/// Writes `old` into `result` in the new order, `keep` candidates at most: each keeps its MS1 score as `ms1_score`, `chosen` and `alternatives` follow
/// their candidates, and `p_first` says how often a first formula like this one is right.
fn reorder(result: &mut Value, old: Vec<Value>, order: &[(usize, f64, usize)], keep: usize) {
    let order = &order[..order.len().min(keep)];
    let sum: f64 = order.iter().map(|o| o.1).sum();
    let new: Vec<Value> = order
        .iter()
        .map(|&(k, score, n)| {
            let mut c = old[k].clone();
            if let Some(m) = c.get("score").cloned() {
                set(&mut c, "ms1_score", m);
            }
            set(&mut c, "score", Value::Num(round(score, 4)));
            let share = if sum > 0.0 { score / sum } else { 0.0 };
            set(&mut c, "confidence", Value::Num(round(share, 4)));
            set(&mut c, "n_explained", Value::Num(n as f64));
            c
        })
        .collect();
    let moved = |v: &Value| match v.f64() {
        Some(i) => order
            .iter()
            .position(|o| o.0 as f64 == i)
            .map_or(Value::Null, |p| Value::Num(p as f64)),
        None => Value::Null,
    };
    if let Some(v) = entry(result, "chosen") {
        *v = moved(v);
    }
    if let Some(Value::Arr(a)) = entry(result, "alternatives") {
        a.iter_mut().for_each(|v| *v = moved(v));
        a.retain(|v| !v.is_null());
    }
    // nothing was chosen when the MS1 search listed nothing: the best one of the MS2 is
    if let Some(v) = entry(result, "chosen").filter(|v| v.is_null()) {
        *v = Value::Num(0.0);
    }
    if let Some(top) = new.first() {
        let num = |c: &Value, key: &str| c.get(key).and_then(Value::f64).unwrap_or(0.0);
        let margin = num(top, "score") - new.get(1).map_or(0.0, |c| num(c, "score"));
        let p = first_right(num(top, "confidence"), margin, num(top, "score"));
        set(result, "p_first", Value::Num(p));
    }
    set(result, "candidates", Value::Arr(new));
}

/// The charge of the feature is one, or unknown: the sub-formulas are those of a singly charged ion.
fn single(result: &Value) -> bool {
    let z = result.get("charge").and_then(|c| c.get("value"));
    z.and_then(Value::f64).is_none_or(|z| z <= 1.0)
}

pub(super) fn text(
    alg: &str,
    s: &ReviewSettings,
    spectra: Named,
    formulas: &[&[u8]],
) -> Result<String> {
    let best = best_spectra(read_spectra(spectra)?);
    let mut out = Out::default();
    out.raw("{\"format\":\"formulas/1\",\"step\":\"formula.ms2@1\",\"algorithm\":")
        .str(alg)
        .raw(",\"features\":[");
    let by_id: std::collections::HashMap<&str, &Spectrum> =
        best.iter().map(|(id, s)| (id.as_str(), s)).collect();
    let mut first = true;
    for f in formulas {
        let doc = json::parse(f)?;
        for feat in doc.get("features").map(Value::arr).unwrap_or(&[]) {
            let mut feat = feat.clone();
            let sp = feat
                .get("id")
                .and_then(Value::str)
                .and_then(|id| by_id.get(id));
            let mz = feat.get("mz").and_then(Value::f64);
            let search = bottom_up::Search::of(&feat);
            if let (Some(sp), Some(mz), Some(result)) = (sp, mz, entry(&mut feat, "result"))
                && single(result)
            {
                let mut old = result
                    .get("candidates")
                    .map(Value::arr)
                    .unwrap_or(&[])
                    .to_vec();
                let listed = old.len();
                old.extend(bottom_up::extra(s, (mz, sp), search, result, &old)?);
                if let Some(order) = order_of(alg, s, mz, sp, &old).filter(|_| !old.is_empty()) {
                    reorder(result, old, &order, listed.max(bottom_up::LISTED));
                    set(&mut feat, "ms2", Value::Bool(true));
                }
            }
            out.raw(if first { "" } else { "," });
            write_value(&mut out, &feat);
            first = false;
        }
    }
    out.raw("]}");
    Ok(out.0)
}

#[cfg(test)]
#[path = "feature_tests.rs"]
mod tests;
