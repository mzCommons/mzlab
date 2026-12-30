//! Candidates the MS1 list of a feature leaves out: every formula of its ion with the halogens too, those whose sub-formulas fit the main fragments
//! joined to the list (bottom-up search, as in BUDDY, doi:10.1038/s41592-023-01850-x; our own code, #9479).

use mzlab_core::composition::{adduct_atoms, compose, parse_elements, Opts as ComposeOpts};
use mzlab_core::elements::{parse_formula, Formula};
use mzlab_core::error::Result;
use mzlab_core::json::{self, Value};
use mzlab_lib::spec::Spectrum;

use super::ReviewSettings;
use crate::attributio::review::explain::prep_ms2;
use crate::sortc::SortC;
use crate::untargeted::formula_id::{candidate_value, every, Candidate, Opts};

/// The elements of the wider search when the user wrote none. F, Cl, Br and I have no part in the MS1 search unless the isotope pattern shows them, and F
/// has no pattern.
const ELEMENTS: &str = "C:1-50,H:0-100,N:0-8,O:0-15,P:0-2,S:0-3,F:0-9,Cl:0-4,Br:0-3,I:0-2";
/// The elements of a fragment: those of the wider search, any count from none.
const FRAGMENT_ELEMENTS: &str = "C:0-50,H:0-100,N:0-8,O:0-15,P:0-2,S:0-3,F:0-9,Cl:0-4,Br:0-3,I:0-2";
/// Candidates a feature may list once the wider search adds some: with the MS1 list of 10, the right formula was often just past the tenth place.
pub(super) const LISTED: usize = 25;
/// Candidates of the wider search, best by mass and fragments, that get the isotope score.
const POOL: usize = 150;
/// Candidates of the wider search that are scored on the whole spectrum.
const SCORED: usize = 30;
/// Most intense peaks under the precursor that the first choice looks at.
const PEAKS: usize = 8;
/// Fewer peaks under the precursor than this tell too little to choose among the formulas: no wider search.
const MIN_PEAKS: usize = 5;

/// The formulas of the fragment ions at `mz` within the fragment tolerance.
fn fragments(mz: f64, neg: bool, ppm: f64) -> Result<Vec<Formula>> {
    let o = ComposeOpts {
        elements: Some(parse_elements(FRAGMENT_ELEMENTS)?),
        ion: if neg { "[M]-" } else { "[M]+" },
        tol: ppm,
        rdb: (-0.5, 100.0),
        max_results: 200,
        ..ComposeOpts::default()
    };
    let v = json::parse(compose(mz, &o)?.as_bytes())?;
    let found = v.get("results").map(Value::arr).unwrap_or(&[]);
    Ok(found
        .iter()
        .filter_map(|x| x.get("formula").and_then(Value::str))
        .map(parse_formula_of)
        .filter(|f| !f.is_empty())
        .collect())
}

fn parse_formula_of(s: &str) -> Formula {
    parse_formula(s.trim_end_matches(['+', '-'])).unwrap_or_default()
}

/// The atoms of the ion: those of the neutral and of the adduct.
fn ion_of(neutral: &str, add: &[(&str, i64)]) -> Formula {
    let mut f = parse_formula_of(neutral);
    for (e, n) in add {
        match f.iter_mut().find(|(s, _)| s == e) {
            Some(x) => x.1 = (x.1 as i64 + n).max(0) as u64,
            None if *n > 0 => f.push((e.to_string(), *n as u64)),
            None => {}
        }
    }
    f
}

fn inside(part: &Formula, whole: &Formula) -> bool {
    part.iter()
        .all(|(e, n)| *n == 0 || whole.iter().any(|(s, m)| s == e && m >= n))
}

fn neutral_of(c: &Value) -> Option<&str> {
    c.get("neutral")
        .and_then(Value::str)
        .or_else(|| c.get("formula").and_then(Value::str))
}

/// How `formula.ms1` searched one feature: the ion of its file, the resolving power of its scan and the limits the user wrote.
pub(super) struct Search {
    ion: Option<String>,
    r200: Option<f64>,
    elements: Option<String>,
    nitrogen: Option<String>,
    rdb_min: Option<f64>,
}

impl Search {
    pub(super) fn of(feature: &Value) -> Search {
        let text = |k: &str| feature.get(k).and_then(Value::str).map(String::from);
        Search {
            ion: text("ion"),
            r200: feature.get("r200").and_then(Value::f64),
            elements: text("elements"),
            nitrogen: text("nitrogen"),
            rdb_min: feature.get("rdb_min").and_then(Value::f64),
        }
    }
}

/// The candidates to add to the list `old` of the feature at `mz`: none for an ion the search does not know or a spectrum of few fragments.
pub(super) fn extra(
    s: &ReviewSettings,
    (mz, sp): (f64, &Spectrum),
    search: Search,
    result: &Value,
    old: &[Value],
) -> Result<Vec<Value>> {
    let ion = result
        .get("ion_searched")
        .and_then(Value::str)
        .map(String::from)
        .or(search.ion);
    let Some(ion) = ion else {
        return Ok(Vec::new());
    };
    let Some((add, sign)) = adduct_atoms(&ion) else {
        return Ok(Vec::new());
    };
    let peaks = main_peaks(s, mz, sp);
    if peaks.len() < MIN_PEAKS {
        return Ok(Vec::new());
    }
    let obs: Vec<(f64, f64)> = result
        .get("observed")
        .map(Value::arr)
        .unwrap_or(&[])
        .iter()
        .filter_map(|p| Some((p.arr().first()?.f64()?, p.arr().get(1)?.f64()?)))
        .collect();
    let with_pattern = !obs.is_empty();
    let mut o = Opts {
        ion: ion.clone(),
        tol_ppm: s.ppm_ion,
        elements: Some(search.elements.unwrap_or_else(|| ELEMENTS.to_string())),
        ..Opts::default()
    };
    if let Some(r) = search.r200 {
        o.r200 = r;
    }
    if let Some(n) = search.nitrogen {
        o.nitrogen = n;
    }
    if let Some(r) = search.rdb_min {
        o.rdb_min = r;
    }
    // without the isotope peaks first: their fit is simulated only for the candidates the fragments support
    let all = every(mz, Vec::new(), &o)?;
    let new: Vec<(&Candidate, Formula)> = all
        .iter()
        .filter_map(|c| {
            let n = c.neutral.as_deref().unwrap_or(&c.formula);
            let listed = old.iter().any(|x| neutral_of(x) == Some(n));
            (!listed).then(|| (c, ion_of(n, add)))
        })
        .collect();
    if new.is_empty() {
        return Ok(Vec::new());
    }
    let mut frags = Vec::with_capacity(peaks.len());
    for p in &peaks {
        frags.push((p.1.sqrt(), fragments(p.0, sign < 0, s.ppm_frag)?));
    }
    let scored = choose(new, &frags, (mz, &obs), &o)?;
    scored
        .into_iter()
        .take(SCORED)
        .map(|(_, c)| {
            let mut v = candidate_value(&c, with_pattern)?;
            if let Value::Obj(o) = &mut v {
                o.push(("from".to_string(), Value::Str("ms2".to_string())));
            }
            Ok(v)
        })
        .collect()
}

/// The most intense peaks under the precursor.
fn main_peaks(s: &ReviewSettings, mz: f64, sp: &Spectrum) -> Vec<(f64, f64)> {
    let (m, y, _) = prep_ms2(&sp.mz, &sp.it, mz, s.rel_min);
    let mut peaks: Vec<(f64, f64)> = m.into_iter().zip(y).filter(|p| p.0 < mz - 1.5).collect();
    peaks.sortc_by(|a, b| b.1.total_cmp(&a.1).then(a.0.total_cmp(&b.0)));
    peaks.truncate(PEAKS);
    peaks
}

/// The hits of the wider search worth a place in the list: (share of the fragments + MS1 score, candidate), best first. `frags` has for each main peak
/// the root of its intensity and its formulas.
fn choose(
    new: Vec<(&Candidate, Formula)>,
    frags: &[(f64, Vec<Formula>)],
    (mz, obs): (f64, &[(f64, f64)]),
    o: &Opts,
) -> Result<Vec<(f64, Candidate)>> {
    let with_pattern = !obs.is_empty();
    let total: f64 = frags.iter().map(|f| f.0).sum();
    let mut ranked: Vec<(f64, f64, &Candidate)> = new
        .iter()
        .filter_map(|(c, whole)| {
            let hit: f64 = frags
                .iter()
                .filter(|f| f.1.iter().any(|part| inside(part, whole)))
                .map(|f| f.0)
                .sum();
            let share = 4.0 * hit / total;
            (hit > 0.0).then_some((share + c.mass_term, share, *c))
        })
        .collect();
    ranked.sortc_by(|a, b| b.0.total_cmp(&a.0).then(a.2.formula.cmp(&b.2.formula)));
    ranked.truncate(POOL);
    let mut scored = Vec::with_capacity(ranked.len());
    for (_, share, c) in ranked {
        let c = match with_pattern {
            true => with_fit(c, mz, obs, o)?,
            false => c.clone(),
        };
        let ms1 = if with_pattern { c.score } else { c.mass_term };
        scored.push((share + ms1, c));
    }
    scored.sortc_by(|a, b| b.0.total_cmp(&a.0).then(a.1.formula.cmp(&b.1.formula)));
    Ok(scored)
}

/// `c` with its MS1 score on the observed isotope peaks: the search again, held to its own formula.
fn with_fit(c: &Candidate, mz: f64, obs: &[(f64, f64)], o: &Opts) -> Result<Candidate> {
    let neutral = c.neutral.as_deref().unwrap_or(&c.formula);
    let ranges: Vec<String> = parse_formula_of(neutral)
        .iter()
        .map(|(e, n)| format!("{e}:{n}-{n}"))
        .collect();
    let one = Opts {
        elements: Some(ranges.join(",")),
        ..o.clone()
    };
    let found = every(mz, obs.to_vec(), &one)?;
    Ok(found
        .into_iter()
        .find(|x| x.formula == c.formula)
        .unwrap_or_else(|| c.clone()))
}

#[cfg(test)]
#[path = "bottom_up_tests.rs"]
mod tests;
