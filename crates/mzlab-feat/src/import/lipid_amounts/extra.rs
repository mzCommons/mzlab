//! What goes beside the sums (#8895, second part): the share of a peak that can be the M+2 isotope of the lipid with one more double bond, and the amount of
//! each acyl chain. Both are evidence for the user: no value is corrected by them.

use super::super::model::{Table, V};
use super::{area, total, Class, Species};
use mzlab_core::samples::conc_in;

/// M+2 minus M0 of two lipids one double bond apart is H2; features this close in m/z and time are taken as one such pair.
const H2: f64 = 2.01565;
const MZ_TOL: f64 = 0.02;
const RT_TOL: f64 = 0.1;

/// Rows of one lipid this close are one place in the run: two transitions or a split peak, not two isomers.
const SAME_MZ: f64 = 0.005;
const SAME_RT: f64 = 0.02;

/// Whether a lipid adds rows at the same m/z and time: the sum may then count one signal twice. Nothing is removed.
pub(super) fn same_place(t: &Table, species: &[Species]) -> bool {
    species.iter().any(|s| {
        s.features.iter().enumerate().any(|(i, &a)| {
            s.features[i + 1..].iter().any(|&b| {
                let (a, b) = (&t.features[a], &t.features[b]);
                (a.mz - b.mz).abs() <= SAME_MZ && (a.rt - b.rt).abs() <= SAME_RT
            })
        })
    })
}

/// Carbon and oxygen atoms of the neutral lipid outside its acyl carbons (for a sphingolipid the base is in the acyl count).
fn head(class: &str) -> Option<(u32, u32)> {
    Some(match class {
        "FA" => (0, 2),
        "Cer" => (0, 3),
        "HexCer" => (6, 8),
        "SM" => (5, 6),
        "CAR" => (7, 4),
        "CE" => (27, 2),
        "MG" => (3, 4),
        "DG" => (3, 5),
        "TG" => (3, 6),
        "PA" => (3, 8),
        "PE" => (5, 8),
        "PC" => (8, 8),
        "PS" => (6, 10),
        "PG" => (6, 10),
        "PI" => (9, 13),
        "LPA" => (3, 7),
        "LPE" => (5, 7),
        "LPC" => (8, 7),
        _ => return None,
    })
}

/// `(carbons, double bonds, linkages)` of a lipid whose sum composition is known.
fn sum(label: &str) -> Option<(u32, u32, String)> {
    let (mut c, mut b, mut links) = (None, None, String::new());
    for (key, v) in super::super::lipid_structure::fields(label, "species") {
        match (key, v) {
            ("totalCarbons", V::Num(n)) => c = Some(n as u32),
            ("totalDoubleBonds", V::Num(n)) => b = Some(n as u32),
            ("linkages", V::List(l)) => links = l.join(" "),
            _ => {}
        }
    }
    Some((c?, b?, links))
}

/// M+2 over M0 from the two 13C and the one 18O ways.
fn m2_ratio(carbons: u32, oxygens: u32) -> f64 {
    let c13 = 0.0107 / 0.9893;
    f64::from(carbons * carbons.saturating_sub(1) / 2) * c13 * c13 + f64::from(oxygens) * 0.00205
}

/// For each lipid and sample, the largest percentage of its area that the M+2 of a lighter lipid at the same time can be; `None` with no such lipid.
pub(super) fn overlap(t: &Table, samples: &[String], class: &str, species: &mut [Species]) {
    let sums: Vec<_> = species.iter().map(|s| sum(&s.label)).collect();
    let mut found: Vec<Vec<Option<f64>>> = vec![vec![None; samples.len()]; species.len()];
    for (h, heavy) in species.iter().enumerate() {
        let (Some((c, b, links)), Some((head_c, head_o))) = (&sums[h], head(class)) else {
            continue;
        };
        let pairs: Vec<(usize, usize)> = species
            .iter()
            .enumerate()
            .filter(|(l, _)| sums[*l].as_ref() == Some(&(*c, b + 1, links.clone())))
            .flat_map(|(_, light)| {
                heavy.features.iter().flat_map(|&x| {
                    light.features.iter().filter_map(move |&y| {
                        let (hf, lf) = (&t.features[x], &t.features[y]);
                        ((hf.mz - lf.mz - H2).abs() <= MZ_TOL && (hf.rt - lf.rt).abs() <= RT_TOL)
                            .then_some((x, y))
                    })
                })
            })
            .collect();
        let ratio = m2_ratio(c + head_c, head_o);
        for (k, sample) in samples.iter().enumerate() {
            let from = total(pairs.iter().map(|p| area(t, p.1, sample)));
            if let (Some(from), Some(own)) = (from, heavy.areas[k]) {
                found[h][k] = Some((100.0 * from * ratio / own).min(100.0));
            }
        }
    }
    for (s, f) in species.iter_mut().zip(found) {
        s.overlap = f;
    }
}

/// The acyl chains a label declares; empty when it gives only their sum.
fn chains_of(label: &str) -> Vec<String> {
    for (key, v) in super::super::lipid_structure::fields(label, "") {
        if let ("chains", V::List(l)) = (key, v) {
            return l.into_iter().filter(|c| c != "0:0").collect();
        }
    }
    Vec::new()
}

/// Amount of each chain (a lipid with the chain twice counts twice) and what stays with no chain declared. Left empty for a mass unit:
/// a mass of lipid is not a mass or a number of chains.
pub(super) fn chains(c: &mut Class) {
    if c.absolute && conc_in(1.0, &c.unit, "nM").is_none() {
        return;
    }
    let parts: Vec<Vec<String>> = c.species.iter().map(|s| chains_of(&s.label)).collect();
    let mut names: Vec<String> = Vec::new();
    parts
        .iter()
        .flatten()
        .for_each(|n| super::push_new(&mut names, n));
    if names.is_empty() {
        return;
    }
    crate::sortc::any_by(&mut names, |a, b| a.cmp(b));
    let n = c.totals.len();
    let at = |k: usize, weight: &dyn Fn(&[String]) -> usize| {
        total(c.species.iter().zip(&parts).map(|(s, p)| {
            let w = weight(p);
            (w > 0).then(|| s.values[k].ok().map(|v| v * w as f64))?
        }))
    };
    c.chains = names
        .iter()
        .map(|name| {
            let weight = |p: &[String]| p.iter().filter(|x| *x == name).count();
            (name.clone(), (0..n).map(|k| at(k, &weight)).collect())
        })
        .collect();
    c.unresolved = (0..n)
        .map(|k| at(k, &|p: &[String]| usize::from(p.is_empty())))
        .collect();
}
