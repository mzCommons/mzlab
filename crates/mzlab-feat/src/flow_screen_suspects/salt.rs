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

/// The organic cation and the organic anion (with its charge) of a structure.
type Pair<'a> = (Option<(&'a str, Formula)>, Option<(Formula, i64)>);

/// `None` for a shape not read here: a neutral part other than water, two different ions of one side, unbalanced charges.
fn organic_parts(smiles: &str) -> Option<Pair<'_>> {
    let alone = !smiles.contains('.');
    // Copies are told by formula: one ion can be written in more than one way.
    let mut cation: Option<(&str, Formula)> = None;
    let mut anion: Option<(Formula, i64)> = None;
    let (mut total, mut anions) = (0, false);
    for part in smiles.split('.') {
        let charge = smiles_charge(part);
        total += charge;
        anions |= charge < 0;
        let Ok(f) = smiles_formula(part) else {
            // A metal the formula reader has no mass for is still a counter-ion.
            let metal = charge != 0 && part.starts_with('[') && part.ends_with(']');
            if metal && part.matches(']').count() == 1 {
                continue;
            }
            return None;
        };
        let organic = carbons(&f) > 0 && !INORGANIC.contains(&elements::fmt(&f).as_str());
        if charge == 0 {
            if elements::fmt(&f) != "H2O" {
                return None;
            }
        } else if charge > 0 && (organic || alone) {
            if charge != 1 || cation.as_ref().is_some_and(|c| !same(&c.1, &f)) {
                return None;
            }
            cation = Some((part, f));
        } else if charge < 0 && organic {
            if anion.as_ref().is_some_and(|a| !same(&a.0, &f)) {
                return None;
            }
            anion = Some((f, -charge));
        }
    }
    // Anions balance the cations; a cation without one is written once.
    (alone || total == i64::from(!anions)).then_some((cation, anion))
}

/// One side of a salt, and what speaks for it being the compound.
struct Side {
    ion: Ion,
    /// The listed mass is that of this ion (of a protonated one, also of its base).
    stated: bool,
    /// At most two carbons: a usual counter-ion.
    small: bool,
}

fn side(mut formula: Formula, hydrogens: i64, permanent: bool, listed: Option<f64>) -> Side {
    let own = elements::mass(&formula);
    if hydrogens != 0 {
        add_h(&mut formula, hydrogens);
    }
    let neutral = elements::mass(&formula);
    let stated = listed.is_some_and(|m| {
        (m - neutral).abs() <= SAME_MASS || (hydrogens < 0 && (m - own).abs() <= SAME_MASS)
    });
    let small = carbons(&formula) <= 2;
    let ion = Ion {
        formula,
        permanent,
        anion: hydrogens > 0,
    };
    Side { ion, stated, small }
}

/// The ions to search for a structure with charges; `listed` is the mass the row states.
/// Empty: the row keeps what its list states (no charge, no organic ion, or a shape not read here).
pub(crate) fn ions(smiles: &str, listed: Option<f64>) -> Vec<Ion> {
    let Some((cation, anion)) = organic_parts(smiles) else {
        return Vec::new();
    };
    let cation = cation.map(|(ion, formula)| {
        let protonated = protonated_nitrogens(ion) > 0;
        side(formula, -i64::from(protonated), !protonated, listed)
    });
    let acid = anion.map(|(formula, charge)| side(formula, charge, false, listed));
    match (cation, acid) {
        (Some(c), Some(a)) => {
            if c.stated || (!a.stated && a.small && !c.small) {
                vec![c.ion]
            } else if a.stated || (c.small && !a.small) {
                vec![a.ion]
            } else {
                vec![c.ion, a.ion]
            }
        }
        (c, a) => c.into_iter().chain(a).map(|s| s.ion).collect(),
    }
}
