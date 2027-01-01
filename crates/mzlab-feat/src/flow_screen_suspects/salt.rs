//! Which ion of a salt is the compound a row is about, for `screen.suspects` and the regulatory package.
//! One organic ion is the compound. With two, the listed mass or a counter-ion of at most two carbons decides; else both are searched.

use super::columns::SAME_MASS;
use crate::parent_formula::{smiles_charge, smiles_formula};
use mzlab_core::elements::{self, Formula};

pub(crate) struct Ion {
    /// The neutral acid or base, or the permanent cation itself.
    pub formula: Formula,
    /// A permanent cation, searched as `[M]+`.
    pub permanent: bool,
    pub anion: bool,
}

/// Carbon ions of inorganic chemistry: they are not the compound of a salt.
const INORGANIC: [&str; 6] = ["C2", "CHO3", "CN", "CNO", "CNS", "CO3"];

fn carbons(f: &Formula) -> u64 {
    f.iter().find(|(e, _)| e == "C").map_or(0, |(_, n)| *n)
}

pub(super) fn protonated_nitrogens(ion: &str) -> i64 {
    ion.split('[')
        .skip(1)
        .filter_map(|s| s.split_once(']'))
        .filter(|(atom, _)| {
            let atom = atom.trim_start_matches(|c: char| c.is_ascii_digit());
            atom.starts_with(['N', 'n']) && atom.contains('H') && atom.contains('+')
        })
        .count() as i64
}

fn same(a: &Formula, b: &Formula) -> bool {
    elements::fmt(a) == elements::fmt(b)
}

fn add_h(f: &mut Formula, n: i64) {
    match f.iter_mut().find(|(e, _)| e == "H") {
        Some((_, h)) => *h = h.saturating_add_signed(n),
        None => f.push(("H".into(), n.max(0) as u64)),
    }
    f.retain(|(_, n)| *n > 0);
}

/// The ions to search for a structure with charges; `listed` is the mass the row states.
/// Empty: the row keeps what its list states (no charge, no organic ion, or a shape not read here).
pub(crate) fn ions(smiles: &str, listed: Option<f64>) -> Vec<Ion> {
    let alone = !smiles.contains('.');
    // Copies are told by formula: one ion can be written in more than one way.
    let mut cation: Option<(&str, Formula)> = None;
    let mut anion: Option<(&str, Formula, i64)> = None;
    let (mut total, mut anions) = (0, false);
    for part in smiles.split('.') {
        let charge = smiles_charge(part);
        let Ok(f) = smiles_formula(part) else {
            // A metal the formula reader has no mass for is still a counter-ion.
            if charge == 0 || !part.starts_with('[') || part.find(']') != Some(part.len() - 1) {
                return Vec::new();
            }
            total += charge;
            anions |= charge < 0;
            continue;
        };
        total += charge;
        anions |= charge < 0;
        let organic = carbons(&f) > 0 && !INORGANIC.contains(&elements::fmt(&f).as_str());
        if charge == 0 {
            if elements::fmt(&f) != "H2O" {
                return Vec::new();
            }
        } else if charge > 0 && (organic || alone) {
            if charge != 1 || cation.as_ref().is_some_and(|c| !same(&c.1, &f)) {
                return Vec::new();
            }
            cation = Some((part, f));
        } else if charge < 0 && organic {
            if anion.as_ref().is_some_and(|a| !same(&a.1, &f)) {
                return Vec::new();
            }
            anion = Some((part, f, -charge));
        }
    }
    // Anions balance the cations; a cation without one is written once.
    if !alone && total != i64::from(!anions) {
        return Vec::new();
    }
    let cation = cation.map(|(ion, mut formula)| {
        let own = elements::mass(&formula);
        let protonated = protonated_nitrogens(ion) > 0;
        if protonated {
            add_h(&mut formula, -1);
        }
        let stated = listed.is_some_and(|m| {
            [own, elements::mass(&formula)]
                .iter()
                .any(|x| (m - x).abs() <= SAME_MASS)
        });
        let small = carbons(&formula) <= 2;
        let ion = Ion {
            formula,
            permanent: !protonated,
            anion: false,
        };
        (ion, stated, small)
    });
    let acid = anion.map(|(_, mut formula, charge)| {
        add_h(&mut formula, charge);
        let stated = listed.is_some_and(|m| (m - elements::mass(&formula)).abs() <= SAME_MASS);
        let small = carbons(&formula) <= 2;
        let ion = Ion {
            formula,
            permanent: false,
            anion: true,
        };
        (ion, stated, small)
    });
    match (cation, acid) {
        (Some((c, c_stated, c_small)), Some((a, a_stated, a_small))) => {
            if c_stated || (!a_stated && a_small && !c_small) {
                vec![c]
            } else if a_stated || (c_small && !a_small) {
                vec![a]
            } else {
                vec![c, a]
            }
        }
        (Some((c, ..)), None) => vec![c],
        (None, Some((a, ..))) => vec![a],
        (None, None) => Vec::new(),
    }
}
