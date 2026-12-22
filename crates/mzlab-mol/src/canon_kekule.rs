//! One Kekulé form per molecule, for the canonical record. Which bonds of an aromatic ring are drawn double is a choice of the writing,
//! not a fact of the molecule, so the canonical order is searched on a record whose aromatic bonds all carry the same label, and the
//! record that comes out is kekulized again from its own numbering. Two writings of one molecule then give the same bytes and one `can()`.

use crate::kekule::{assign, Facts};
use crate::model::{Mol, Status, Stereo};

/// The order that stands for "aromatic" while the canonical order is searched. It never leaves this module: the record the caller gets
/// back carries single and double bonds only.
const AROMATIC: u8 = 4;

/// The record with every aromatic bond labelled `AROMATIC`, so that the search cannot tell two Kekulé forms apart.
pub(crate) fn flat(m: &Mol) -> Mol {
    let arom = m.aromatic_bonds();
    let mut out = m.clone();
    for (b, &a) in out.bonds.iter_mut().zip(&arom) {
        if a {
            b.o = AROMATIC;
        }
    }
    out
}

/// Kekulizes the aromatic rings of the record again, from its own numbering: the same molecule in the same order always gets the same
/// double bonds. Nothing is touched when the perception finds no aromatic ring, when a stereo element sits on one of those bonds, or
/// when no assignment exists (the record keeps the form it came with).
pub(crate) fn normalize(m: &mut Mol) {
    let arom = m.aromatic_bonds();
    if !arom.contains(&true) || on_aromatic(m, &arom) {
        return;
    }
    let ends: Vec<(usize, usize)> = m
        .bonds
        .iter()
        .map(|b| (b.a as usize, b.b as usize))
        .collect();
    let mut orders: Vec<u8> = m
        .bonds
        .iter()
        .zip(&arom)
        .map(|(b, &a)| if a { 0 } else { b.o })
        .collect();
    let atoms: Vec<Facts> = m
        .atoms
        .iter()
        .map(|a| Facts {
            el: &a.el,
            chg: i32::from(a.chg),
            h: u32::from(a.h),
        })
        .collect();
    if assign(&ends, &mut orders, &atoms).is_none() {
        return;
    }
    for (b, o) in m.bonds.iter_mut().zip(&orders) {
        b.o = *o;
    }
}

/// Whether a double-bond stereo element sits on an aromatic bond: its cis/trans would lose its bond if the ring were kekulized again.
fn on_aromatic(m: &Mol, arom: &[bool]) -> bool {
    m.stereo.iter().any(|s| match s {
        Stereo::Db { a, b, status, .. } => {
            *status != Status::Unknown
                && m.bonds.iter().zip(arom).any(|(x, &f)| {
                    f && x.a.min(x.b) == (*a).min(*b) && x.a.max(x.b) == (*a).max(*b)
                })
        }
        Stereo::Tetra { .. } => false,
    })
}
