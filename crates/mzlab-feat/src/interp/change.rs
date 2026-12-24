//! The modification of a row from what linked it to the parent, in the order of the link: a hypothesis on its reference ion, one on another ion of its family
//! (`evid::match_hypotheses_in`), an arc of the network (`tp::network`). A product none of them gives a formula says why.

use std::collections::BTreeMap;

use mzlab_core::elements::{mass, Formula};

use super::build::Inputs;
use super::edit::{self, Candidate};
use crate::finder_base::series::Hyp;
use crate::hypo::parse_delta;
use crate::table::{ROLE_ISOTOPE, ROLE_M};
use crate::tp::{NetworkLink, ST_TP, VIA_FORMULA, VIA_MS2};

/// What is known of the change of a row (the fields of `RowInterp` with the same names).
#[derive(Default)]
pub struct Change {
    pub list: Vec<Candidate>,
    pub on: Option<(f64, u8)>,
    pub from: Option<(u32, String)>,
    pub why: Option<&'static str>,
}

/// The rows the network explains: the arc of each and its neutral formula, when the row it comes from has one.
pub struct Changes<'a> {
    network: BTreeMap<usize, (&'a NetworkLink, Option<Formula>)>,
}

impl<'a> Changes<'a> {
    pub fn of(inp: &Inputs<'a>, hyps: &[&Hyp]) -> Self {
        let mut network: BTreeMap<usize, (&NetworkLink, Option<Formula>)> = BTreeMap::new();
        for link in &inp.table.tp.network {
            let from = link.from as usize;
            let source = if link.from == inp.table.tp.parent_row {
                Some(inp.parent.neutral.clone())
            } else if let Some((_, f)) = network.get(&from) {
                f.clone()
            } else {
                by_hypothesis(inp, hyps, from)
                    .0
                    .first()
                    .and_then(|c| mzlab_core::elements::parse_formula(&c.neutral_formula).ok())
            };
            let formula = source.and_then(|f| changed(&f, &link.delta));
            network.insert(link.row as usize, (link, formula));
        }
        Changes { network }
    }

    pub fn row(&self, inp: &Inputs, hyps: &[&Hyp], row: usize) -> Change {
        let list = by_score(inp, hyps, row);
        if !list.is_empty() {
            return Change {
                list,
                ..Change::default()
            };
        }
        let (list, on) = by_hypothesis(inp, hyps, row);
        let tp = &inp.table.tp;
        if !list.is_empty() || tp.status.get(row) != Some(&ST_TP) {
            return Change {
                list,
                on,
                ..Change::default()
            };
        }
        let Some((link, formula)) = self.network.get(&row) else {
            let ms2 = tp.via.get(row).is_some_and(|v| v & VIA_MS2 != 0);
            return Change {
                why: Some(if ms2 { "ms2" } else { "hypothesis" }),
                ..Change::default()
            };
        };
        // the ion of the product carries what the ion of the parent carries
        let shift = inp.parent.mz - mass(&inp.parent.neutral);
        let list: Vec<Candidate> = formula
            .iter()
            .map(|f| edit::of_network(f, &inp.parent.neutral, inp.table.mz[row], shift))
            .collect();
        Change {
            why: list.is_empty().then_some("network"),
            list,
            on: None,
            from: Some((inp.table.id(link.from as usize), link.rule.clone())),
        }
    }
}

/// The candidates of a row and, when they come from another ion of its family, that ion: the reference ion first, then the others in the order of the
/// link (the roots, then the rest). An isotope peak is never the ion of a hypothesis.
fn by_hypothesis(inp: &Inputs, hyps: &[&Hyp], row: usize) -> (Vec<Candidate>, Option<(f64, u8)>) {
    let t = inp.table;
    let at = |mz: f64| edit::candidates_with(mz, &inp.parent.neutral, hyps, inp.link.match_ppm);
    let own = at(t.mz[row]);
    if !own.is_empty() || t.tp.status.get(row) != Some(&ST_TP) {
        return (own, None);
    }
    let of = |root: bool| {
        t.members(row)
            .filter(move |&k| (t.member_role[k] == ROLE_M) == root)
            .filter(|&k| t.member_role[k] != ROLE_ISOTOPE)
    };
    of(true)
        .chain(of(false))
        .map(|k| (at(t.member_mz[k]), (t.member_mz[k], t.member_role[k])))
        .find(|(c, _)| !c.is_empty())
        .map_or((own, None), |(c, ion)| (c, Some(ion)))
}

/// The candidates of a product the score chose (`tp::score`), best first; a formula that is also the one of a hypothesis keeps its source.
fn by_score(inp: &Inputs, hyps: &[&Hyp], row: usize) -> Vec<Candidate> {
    let (t, shift) = (inp.table, inp.parent.mz - mass(&inp.parent.neutral));
    if t.tp.via.get(row).is_none_or(|v| v & VIA_FORMULA == 0) {
        return Vec::new();
    }
    let known = edit::candidates_with(t.mz[row], &inp.parent.neutral, hyps, inp.link.match_ppm);
    let of = |formula: &str| {
        if let Some(c) = known.iter().find(|c| c.neutral_formula == formula) {
            return Some(c.clone());
        }
        let f = mzlab_core::elements::parse_formula(formula).ok()?;
        Some(Candidate {
            source: "formula",
            ..edit::of_network(&f, &inp.parent.neutral, t.mz[row], shift)
        })
    };
    let best = t.tp.fit_of(row).iter();
    best.filter_map(|c| of(&c.neutral_formula)).collect()
}

/// `f` after the change `delta` of a rule; `None` when it takes atoms the formula does not have.
fn changed(f: &Formula, delta: &str) -> Option<Formula> {
    let mut n: BTreeMap<String, i64> = BTreeMap::new();
    for (e, k) in f {
        *n.entry(e.clone()).or_insert(0) += *k as i64;
    }
    for (e, k) in parse_delta(delta).ok()? {
        *n.entry(e).or_insert(0) += k;
    }
    n.retain(|_, k| *k != 0);
    n.into_iter()
        .map(|(e, k)| Some((e, k.try_into().ok()?)))
        .collect()
}
