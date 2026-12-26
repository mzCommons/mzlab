//! The SMILES of a product without the brackets that say nothing: the record writes every atom as `[CH2]`, people and other programs expect `C`.

use mzlab_mol::Mol as Record;

/// The valences a reader of SMILES gives an atom written without brackets.
fn valences(el: &str) -> &'static [u32] {
    match el {
        "B" => &[3],
        "C" => &[4],
        "N" | "P" => &[3, 5],
        "O" => &[2],
        "S" => &[2, 4, 6],
        "F" | "Cl" | "Br" | "I" => &[1],
        _ => &[],
    }
}

/// The SMILES of a record without stereochemistry, and its atoms in the order written: an atom keeps its brackets when a charge, an isotope, a radical or its hydrogens need them.
pub(super) fn smiles(m: &Record) -> Option<(String, Vec<u32>)> {
    let (text, order) = m.to_smiles_with_order().ok()?;
    let mut used = vec![0u32; m.atoms.len()];
    for b in &m.bonds {
        used[b.a as usize] += u32::from(b.o);
        used[b.b as usize] += u32::from(b.o);
    }
    let plain = |i: usize| {
        let a = &m.atoms[i];
        let full = valences(&a.el).iter().find(|v| **v >= used[i]);
        a.chg == 0
            && a.iso == 0
            && a.rad == 0
            && full.is_some_and(|v| v - used[i] == u32::from(a.h))
    };
    let mut parts = text.split('[');
    let mut out = parts.next()?.to_string();
    for (part, &i) in parts.zip(&order) {
        match part.split_once(']') {
            Some((_, rest)) if plain(i as usize) => {
                out.push_str(&m.atoms[i as usize].el);
                out.push_str(rest);
            }
            _ => {
                out.push('[');
                out.push_str(part);
            }
        }
    }
    Some((out, order))
}
