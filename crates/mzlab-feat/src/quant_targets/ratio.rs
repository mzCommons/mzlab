//! Ion ratios of a target list (`compound` column, `role` `quantifier`/`qualifier`): in each file the area of a qualifier over the area of the
//! quantifier of its compound, judged against the median of the standard files by the rules of the MRM ratios (`mzlab_core::ion_judge`). SIM ions and
//! ions extracted from full scans share no precursor, so the list says which belong together: m/z and time alone would pair coeluting compounds.

use mzlab_core::signal::median_opt as median;
use std::collections::HashMap;

use mzlab_core::error::Result;
use mzlab_core::ion_judge::{Judged, APEX_TOL, IONRATIO_HEAD};
use mzlab_core::json::Out;

use super::run::Row;
use super::targets::{bad, Ion, Target};

/// The quantifier (index in `targets`) of every qualifier of the list; `None` for the other rows, and nothing at all when no row is an ion of a compound.
pub(crate) type Pairs = Option<Vec<Option<usize>>>;

/// The pairs of the list. A compound with qualifiers needs one quantifier: the row marked so, else its only row that is not a qualifier.
pub(crate) fn pairs(targets: &[Target]) -> Result<Pairs> {
    if targets.iter().all(|t| t.ion.is_none()) {
        return Ok(None);
    }
    // per compound: the row marked quantifier, the first unmarked row, and whether there is a second one
    let mut of: HashMap<&str, (Option<usize>, Option<usize>, bool)> = HashMap::new();
    for (i, t) in targets.iter().enumerate() {
        if t.ion.is_some() && t.compound.is_empty() {
            return Err(bad(t.line, "no_compound"));
        }
        let c = of.entry(&t.compound).or_default();
        match t.ion {
            Some(Ion::Quantifier) if c.0.is_some() => {
                return Err(bad(t.line, &format!("two_quantifiers {}", t.compound)));
            }
            Some(Ion::Quantifier) => c.0 = Some(i),
            Some(Ion::Qualifier) => {}
            None => (c.1, c.2) = (c.1.or(Some(i)), c.1.is_some()),
        }
    }
    let pair = |t: &Target| {
        if t.ion != Some(Ion::Qualifier) {
            return Ok(None);
        }
        let (marked, plain, more) = of[&*t.compound];
        let q = marked.or(plain.filter(|_| !more));
        q.map(Some)
            .ok_or_else(|| bad(t.line, &format!("no_quantifier {}", t.compound)))
    };
    targets.iter().map(pair).collect::<Result<_>>().map(Some)
}

/// The ion ratio of every row: `rows` hold every target of every file, in file then target order. A ratio needs both peaks detected and their apexes
/// within `APEX_TOL`.
pub(crate) fn judge(rows: &[Row], pairs: &[Option<usize>], standard: &[bool]) -> Vec<Judged> {
    let n = pairs.len();
    let ratio: Vec<Option<f64>> = (rows.iter())
        .enumerate()
        .map(|(i, r)| {
            let quant = &rows[i - r.target + pairs[r.target]?];
            let (a, b) = (r.hit.as_ref()?, quant.hit.as_ref()?);
            let one_peak = r.detected() && quant.detected() && (a.rt - b.rt).abs() <= APEX_TOL;
            (one_peak && a.area > 0.0 && b.area > 0.0).then(|| a.area / b.area)
        })
        .collect();
    let refs: Vec<Option<f64>> = (0..n)
        .map(|t| {
            let of_target = (rows.iter().zip(&ratio)).skip(t).step_by(n);
            let of_standards = of_target.filter(|(r, _)| standard[r.file]);
            median(&mut of_standards.filter_map(|(_, v)| *v).collect::<Vec<f64>>())
                .filter(|&m| m > 0.0)
        })
        .collect();
    // the most intense ion of each compound, kept at its quantifier: a qualifier above the quantifier counts as the top
    let mut top = vec![1.0f64; n];
    for (q, m) in pairs.iter().zip(&refs) {
        if let (Some(q), Some(m)) = (q, m) {
            top[*q] = top[*q].max(*m);
        }
    }
    (rows.iter().zip(&ratio))
        .map(|(r, v)| match (v, pairs[r.target]) {
            (Some(v), Some(q)) => Judged::of(*v, refs[r.target], top[q]),
            _ => Judged::default(),
        })
        .collect()
}

/// The members of a JSON row after the others: numbers as in the table, the verdicts as words, no value `null`.
pub(crate) fn json(o: &mut Out, j: &Judged) {
    let names = IONRATIO_HEAD.trim_start_matches(',').split(',');
    for (k, (name, v)) in names.zip(j.texts()).enumerate() {
        o.raw(",").str(name).raw(":");
        match v.as_str() {
            "" => o.raw("null"),
            v if k >= 3 => o.str(v),
            v => o.raw(v),
        };
    }
}
