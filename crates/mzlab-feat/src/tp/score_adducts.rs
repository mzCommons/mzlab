//! The adducts a product is searched as. A parent that ionises mostly as [M+Na]+ gives products that show as [M+Na]+, [M+NH4]+ or a weak [M+H]+, so a row is
//! read as the ion of every adduct the parent itself shows in the files, not only as the plain one (#10103). The score and its weights are the same for all of
//! them; what an adduct changes is the neutral mass of the row, and the parts that compare its MS2 with the one of the parent, which are not read for a row
//! seen under another adduct than the one of the parent (the fragments and the losses of a sodiated ion are not those of a protonated one).

use mzlab_core::adduct_table::{composition, ion_terms};
use mzlab_core::elements::{mass, parse_formula, Formula};
use mzlab_core::roles::PROTON;

use super::{counts_of, formula_text, formulas_near, Counts, Ranker, Via, HYP_PPM};
use crate::aligned::Aligned;
use crate::hypo::{Hypothesis, SRC_CLEAVAGE, SRC_RULE};
use crate::sortc::SortC;
use crate::table::ROLE_ADDUCT;
use crate::tp_block::VIA_FORMULA;

/// Adducts of a series, the plain ion first: the ones a parent can show.
const POSITIVE: [&str; 4] = ["[M+H]+", "[M+Na]+", "[M+NH4]+", "[M+K]+"];
const NEGATIVE: [&str; 3] = ["[M-H]-", "[M+Cl]-", "[M+HCOO]-"];
/// An adduct counts as shown by the parent when its row, at the retention time of the parent, has at least this share of the area of the strongest ion
/// of the parent in any file. Written before it was measured; the measure is in `docs/agenti/tp-adducts-esters.md`.
pub const SHOWN_SHARE: f64 = 0.03;
const PPM: f64 = 5.0;

/// One adduct: its name and what it adds to the neutral mass to give the m/z (electrons included).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::tp) struct Adduct {
    pub name: &'static str,
    pub shift: f64,
}

impl Adduct {
    fn of(name: &'static str, polarity: i8) -> Option<Adduct> {
        let (k, shift, z) = ion_terms(name)?;
        // the plain ion keeps the proton mass of `neutral_of`, so that a parent with one adduct reads its rows as before
        let shift = if name == plain(polarity) {
            f64::from(polarity.signum()) * PROTON
        } else {
            shift
        };
        (k == 1 && z == polarity.signum()).then_some(Adduct { name, shift })
    }

    /// The ion formula of a neutral formula under this adduct, as text; None for a formula the adduct cannot be put on.
    pub fn ion_text(&self, neutral: &[(String, i64)]) -> Option<String> {
        let (_, add, sub, _) = composition(self.name)?;
        let mut c: Vec<(String, i64)> = neutral.to_vec();
        let mut put = |f: &Formula, sign: i64| {
            for (e, n) in f {
                match c.iter_mut().find(|x| &x.0 == e) {
                    Some(x) => x.1 += sign * *n as i64,
                    None if sign > 0 => c.push((e.clone(), *n as i64)),
                    None => return false,
                }
            }
            true
        };
        let part = |t: &str| {
            if t.is_empty() {
                Some(Formula::new())
            } else {
                parse_formula(t).ok()
            }
        };
        let ok = put(&part(add)?, 1) && put(&part(sub)?, -1);
        (ok && c.iter().all(|x| x.1 >= 0)).then(|| super::formula_text(&c))
    }
}

/// The adduct of the polarity that the products are searched as when nothing is asked.
pub(super) fn plain(polarity: i8) -> &'static str {
    if polarity < 0 {
        "[M-H]-"
    } else {
        "[M+H]+"
    }
}

/// The adduct a hypothesis was made as. A registry read back from the stored state keeps no adduct name (`adduct` is empty), so the name is found by the
/// shift of its m/z over its neutral mass: the same registry gives the same adduct in memory, under a budget and in the .wasm.
pub(in crate::tp) fn adduct_of(h: &Hypothesis) -> &'static str {
    if !h.adduct.is_empty() {
        return h.adduct;
    }
    let names: &[&'static str] = if h.polarity < 0 { &NEGATIVE } else { &POSITIVE };
    names
        .iter()
        .copied()
        .find(|n| {
            Adduct::of(n, h.polarity).is_some_and(|a| (h.mz - h.neutral - a.shift).abs() < 1e-4)
        })
        .unwrap_or_else(|| plain(h.polarity))
}

/// What the parent shows. The first adduct is the primary one (the one the hypotheses were made as, the plain one by default), then the others the parent
/// shows, plain ion first. A row that holds the parent with its adducts as members counts them as shown; a row of its own counts when its area is
/// `SHOWN_SHARE` of the strongest ion of the parent. Nothing else in the table is read, so a parent that shows one ion gives that adduct alone.
pub(in crate::tp) fn shown(
    aligned: &Aligned,
    parent_row: usize,
    neutral: f64,
    primary: &'static str,
    (polarity, rt_tol): (i8, f64),
) -> Vec<Adduct> {
    let mut out: Vec<Adduct> = Adduct::of(primary, polarity).into_iter().collect();
    if parent_row >= aligned.len() || out.is_empty() {
        return out;
    }
    let rt = aligned.rt[parent_row];
    let names: &[&'static str] = if polarity < 0 { &NEGATIVE } else { &POSITIVE };
    let candidates: Vec<Adduct> = names
        .iter()
        .filter(|n| **n != primary)
        .filter_map(|n| Adduct::of(n, polarity))
        .collect();
    let files = 0..aligned.n_files;
    let strength = |a: &Adduct| -> f64 {
        let mz = neutral + a.shift;
        let tol = mz * PPM * 1e-6;
        (0..aligned.len())
            .filter(|&r| (aligned.mz[r] - mz).abs() <= tol && (aligned.rt[r] - rt).abs() <= rt_tol)
            .map(|r| aligned.largest(r, files.clone()))
            .fold(0.0, f64::max)
    };
    let top = out
        .iter()
        .chain(&candidates)
        .map(&strength)
        .fold(0.0, f64::max);
    for a in candidates {
        let member = member_of(aligned, parent_row, neutral + a.shift);
        if member || (top > 0.0 && strength(&a) >= SHOWN_SHARE * top) {
            out.push(a);
        }
    }
    out
}

/// Whether the row holds an ion at `mz` (within `PPM`) that is an adduct of its reference ion (`member_role`).
fn member_of(aligned: &Aligned, row: usize, mz: f64) -> bool {
    if aligned.member_start.len() <= row + 1 {
        return false;
    }
    let (from, to) = (
        aligned.member_start[row] as usize,
        aligned.member_start[row + 1] as usize,
    );
    (from..to).any(|k| {
        aligned.member_role.get(k) == Some(&ROLE_ADDUCT)
            && (aligned.member_mz[k] - mz).abs() <= mz * PPM * 1e-6
    })
}

/// The rows `merged` took out, each with the row it was joined into.
#[derive(Default)]
pub(super) struct Merged(std::collections::BTreeMap<usize, usize>);

impl Merged {
    pub(super) fn contains(&self, r: &usize) -> bool {
        self.0.contains_key(r)
    }
    /// (row joined, row it was joined into), by joined row.
    pub(super) fn pairs(&self) -> Vec<(u32, u32)> {
        self.0.iter().map(|(&a, &b)| (a as u32, b as u32)).collect()
    }
}

/// The rows that are one compound seen under several adducts: same best neutral formula, retention times within `rt_tol`, at least two different adducts.
/// The row with the largest area stays; the others are returned, each with the row it was joined into, and are not counted as products of their own (their formula and adduct stay on them as
/// evidence). The areas are never added: the ionisations differ. A row is only returned when nothing else (a rule, an imported list: a bit of `via` other than the formula) explains it.
pub(super) fn merged(
    best: &[(usize, String, Option<String>)],
    aligned: &Aligned,
    rt_tol: f64,
    via: &[u8],
) -> Merged {
    let mut out = Merged::default();
    let mut by: std::collections::BTreeMap<&str, Vec<usize>> = std::collections::BTreeMap::new();
    for (i, (_, formula, _)) in best.iter().enumerate() {
        by.entry(formula.as_str()).or_default().push(i);
    }
    for mut group in by.into_values() {
        group.sortc_by(|&a, &b| aligned.rt[best[a].0].total_cmp(&aligned.rt[best[b].0]));
        let mut start = 0;
        for k in 1..=group.len() {
            let apart = k == group.len()
                || aligned.rt[best[group[k]].0] - aligned.rt[best[group[k - 1]].0] > rt_tol;
            if !apart {
                continue;
            }
            let cluster = &group[start..k];
            start = k;
            let kinds: std::collections::BTreeSet<&Option<String>> =
                cluster.iter().map(|&i| &best[i].2).collect();
            if cluster.len() < 2 || kinds.len() < 2 {
                continue;
            }
            let area = |i: usize| aligned.largest(best[i].0, 0..aligned.n_files);
            let keep = cluster
                .iter()
                .copied()
                .max_by(|&a, &b| area(a).total_cmp(&area(b)).then(b.cmp(&a)));
            for &i in cluster {
                if let Some(k) = keep.filter(|&k| k != i && via[best[i].0] & !VIA_FORMULA == 0) {
                    out.0.insert(best[i].0, best[k].0);
                }
            }
        }
    }
    out
}

impl Ranker<'_, '_> {
    /// The cost of a reading under another adduct than the first: the parent shows m adducts and the best reading of a row is chosen among them, so a
    /// reading under an added adduct loses ln(m). The reading under the first adduct keeps its score, so a product the old score found is found as before.
    pub(super) fn trials(&self, adduct: Option<&str>) -> f64 {
        let added = adduct.is_some_and(|n| self.adducts.first().is_some_and(|a| a.name != n));
        if added {
            libm::log(self.adducts.len() as f64)
        } else {
            0.0
        }
    }

    /// The adduct of a row's formula when it is not the plain ion of the polarity (evidence of the row), else None.
    pub(super) fn adduct_name(&self, k: usize) -> Option<String> {
        let a = self.adducts.get(k)?;
        (a.name != plain(self.inp.polarity)).then(|| a.name.to_string())
    }

    /// The ion formula of a formula read under the adduct `name` (the plain ion when None).
    pub(super) fn ion_of(&self, name: Option<&str>, c: &Counts, z: i32) -> String {
        name.and_then(|n| self.adducts.iter().find(|a| a.name == n))
            .and_then(|a| a.ion_text(c))
            .unwrap_or_else(|| super::ion_text(c, z))
    }

    /// The formulas of the row, each with the adduct it was read under (an index of `adducts`): in the elements of the parent, those of the hypotheses it does
    /// not reach, and those of a conjugate of a formula of the parent. The primary adduct is read first, so a formula that two adducts reach keeps the first.
    pub(super) fn formulas(&self, mz: f64) -> Vec<(Counts, f64, Via, usize)> {
        let mut out: Vec<(Counts, f64, Via, usize)> = Vec::new();
        let mut known: Vec<String> = Vec::new();
        // free formulas are searched under the first adduct only: under the others a row is tested against the hypotheses, never against every formula
        for (k, a) in self.adducts.iter().enumerate().take(1) {
            let neutral = mz - a.shift;
            for (c, ppm) in formulas_near(neutral, &self.limits, mz) {
                if !known.contains(&formula_text(&c)) {
                    known.push(formula_text(&c));
                    out.push((c, ppm, Via::Envelope, k));
                }
            }
        }
        for h in self.inp.hyps {
            let Some(c) = parse_formula(&h.formula).ok().map(|f| counts_of(&f)) else {
                continue;
            };
            for (k, a) in self.adducts.iter().enumerate() {
                let at_mz = if adduct_of(h) == a.name {
                    h.mz
                } else {
                    h.neutral + a.shift
                };
                let ppm = (mz - at_mz) / at_mz * 1e6;
                if ppm.abs() <= HYP_PPM && !c.is_empty() && !known.contains(&formula_text(&c)) {
                    known.push(formula_text(&c));
                    out.push((c.clone(), ppm, Via::Hypothesis, k));
                }
            }
        }
        for (k, a) in self.adducts.iter().enumerate().take(1) {
            let mut more = Vec::new();
            self.conjugates(mz - a.shift, mz, &mut known, &mut more);
            out.extend(more.into_iter().map(|(c, ppm, via)| (c, ppm, via, k)));
        }
        out
    }
}

/// The hypotheses of the rules and of the cleavages again at every other adduct the parent shows (gate 3 matches a row to a hypothesis under any of
/// them). The neutral parent is read from the first hypothesis: its m/z minus the shift of its adduct.
pub(in crate::tp) fn under_other_adducts(
    hyps: &[Hypothesis],
    aligned: &Aligned,
    parent: (usize, f64),
    rt_tol: f64,
) -> Vec<Hypothesis> {
    let Some(first) = hyps.first() else {
        return Vec::new();
    };
    let own = first.mz - first.neutral;
    let adducts = shown(
        aligned,
        parent.0,
        parent.1 - own,
        adduct_of(first),
        (first.polarity, rt_tol),
    );
    let mut more = Vec::new();
    for a in adducts.iter().filter(|a| a.name != adduct_of(first)) {
        for h in hyps {
            if adduct_of(h) == adduct_of(first) && h.sources & (SRC_RULE | SRC_CLEAVAGE) != 0 {
                more.push(Hypothesis {
                    mz: h.neutral + a.shift,
                    adduct: a.name,
                    ..h.clone()
                });
            }
        }
    }
    more
}
