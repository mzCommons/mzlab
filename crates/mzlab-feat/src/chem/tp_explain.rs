//! The part of `tp-structures/1` written on request (`pieces`): the peaks used of the two spectra and, for a structure, the piece each of them comes
//! from with what the peak says for or against it.

use mzlab_core::elements;
use mzlab_core::json::{round, Out};

use super::tp_products::Product;
use super::tp_rank::{Reading, Spectra};
use super::tp_structures::atoms;

/// `spectra`: the peaks used, in the order `explains` counts them.
pub(super) fn write_spectra(o: &mut Out, r: &Reading) {
    let (own, parent) = r.peaks.split_at(r.own);
    for (name, list) in [("product", own), ("parent", parent)] {
        o.raw(if name == "product" {
            ",\"spectra\":{"
        } else {
            ","
        })
        .str(name)
        .raw(":[");
        for (n, p) in list.iter().enumerate() {
            o.raw(if n > 0 { ",{\"mz\":" } else { "{\"mz\":" })
                .num(round(p.0, 4))
                .raw(",\"height\":")
                .num(round(p.1 * 100.0, 1))
                .raw("}");
        }
        o.raw("]");
    }
    o.raw("}");
}

/// `change`, `unexplained` and `explains` of structure `i`. A peak with no `atoms` is one the structure does not explain; one that says nothing either is left out.
pub(super) fn write_explained(o: &mut Out, list: &[Product], r: &Reading, s: &Spectra, i: usize) {
    let p = &list[i];
    let changed: Vec<usize> = (0..p.written.len())
        .filter(|at| !p.gained[p.written[*at] as usize].is_empty())
        .collect();
    // the share of the signal of the product, among the peaks used, that no piece explains
    let signal = |all: bool| -> f64 {
        (0..r.own)
            .filter(|k| all || r.piece(list, s, i, *k).is_none())
            .map(|k| r.peaks[k].1)
            .sum()
    };
    o.raw(",\"change\":");
    atoms(o, &changed);
    let whole = signal(true);
    o.raw(",\"unexplained\":").num(if whole > 0.0 {
        round(signal(false) / whole, 3)
    } else {
        0.0
    });
    o.raw(",\"explains\":[");
    let says = r.over_the_rest(i);
    let mut first = true;
    for (k, x) in says.iter().enumerate() {
        let (piece, x) = (r.piece(list, s, i, k), round(*x, 2));
        if piece.is_none() && x == 0.0 {
            continue;
        }
        o.raw(if first { "{\"of\":" } else { ",{\"of\":" })
            .str(if k < r.own { "product" } else { "parent" })
            .raw(",\"peak\":")
            .int((if k < r.own { k } else { k - r.own }) as i64)
            .raw(",\"log_odds\":")
            .num(x);
        first = false;
        if let Some(p) = piece {
            o.raw(",\"formula\":")
                .str(&elements::fmt(&p.formula))
                .raw(",\"error\":")
                .num(round(p.error, 4))
                .raw(",\"hydrogens\":")
                .int(i64::from(p.hydrogens))
                .raw(",\"cuts\":")
                .int(p.cuts as i64)
                .raw(",\"atoms\":");
            atoms(o, &p.atoms);
        }
        o.raw("}");
    }
    o.raw("]");
}
