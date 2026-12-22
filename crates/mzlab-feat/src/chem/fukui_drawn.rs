//! What the Fukui engine needs of a flat drawing (`fukui-drawn/1`): the atoms with every hydrogen, the bonds with the aromatic ones marked, and the
//! stereo the drawing fixes, as arrangements of atom indices that a 3D shape can be checked against. The engine builds the shape
//! (`mzlab_chem::view`); here nothing is guessed: what the drawing leaves open is counted in `open_stereo`.

use super::fukui_3d::{keyed, Error as Refusal};
use mzlab_core::error::{Error, Result};
use mzlab_core::json::Out;
use mzlab_mol::{Cfg, Mol, Parity, Stereo};

/// Elements the shape can be built of: those of the engine without Si (no ETKDG lengths for it here).
const BUILT: [u16; 10] = [1, 6, 7, 8, 9, 15, 16, 17, 35, 53];

/// Rows of atom, atom and order, 4 for an aromatic bond.
pub(super) fn bond_rows(mol: &Mol) -> Vec<i64> {
    let row = |(b, arom): (&mzlab_mol::Bond, bool)| {
        let order = if arom { 4 } else { i64::from(b.o) };
        [i64::from(b.a), i64::from(b.b), order]
    };
    let aromatic = mol.aromatic_bonds();
    mol.bonds.iter().zip(aromatic).flat_map(row).collect()
}

pub(super) fn list(o: &mut Out, name: &str, v: impl Iterator<Item = i64>) {
    o.raw(",\"").raw(name).raw("\":[");
    for (i, x) in v.enumerate() {
        o.raw(if i > 0 { "," } else { "" }).int(x);
    }
    o.raw("]");
}

/// The stereo of the record as rows of indices. A tetrahedral row is centre, four neighbours (-1 for a lone pair) and 1 when the last three run
/// counterclockwise seen from the first, else 0; a double bond row is a, b, a neighbour of each and 1 for cis, 0 for trans.
fn stereo(mol: &Mol, first_h: &[usize]) -> (Vec<i64>, Vec<i64>) {
    let (mut tetra, mut double) = (Vec::new(), Vec::new());
    for s in &mol.stereo {
        match s {
            Stereo::Tetra {
                c,
                refs: Some(r),
                par: Some(p),
                ..
            } => {
                let last = r.get(3).map_or_else(
                    || {
                        let c = *c as usize;
                        if mol.atoms[c].h == 1 {
                            first_h[c] as i64
                        } else {
                            -1
                        }
                    },
                    |&v| i64::from(v),
                );
                tetra.push(i64::from(*c));
                tetra.extend(r[..3].iter().map(|&v| i64::from(v)));
                tetra.extend([last, i64::from(*p == Parity::Ccw)]);
            }
            Stereo::Db {
                a,
                b,
                refs: Some(r),
                cfg: Some(c),
                ..
            } => double.extend([*a, *b, r[0], r[1], u32::from(*c == Cfg::Cis)].map(i64::from)),
            _ => {}
        }
    }
    (tetra, double)
}

/// `fukui-drawn/1` of a drawn molfile, or the refusal of the 3D gate for the same reason (`error.fukui.*`). Atoms keep the order of the file; the
/// hydrogens that the drawing leaves out follow, those of the first atom first. `xy` is the drawing, for the direction of the picture.
pub fn drawn_json(molfile: &str) -> Result<String> {
    let mol = Mol::from_molfile(molfile).map_err(|_| Error::new("error.fukui.parse"))?;
    if mol.atoms.is_empty() || !mol.variable.is_empty() {
        return Err(Error::new("error.fukui.parse"));
    }
    if mol.piece_members().len() > 1 {
        return Err(keyed(Refusal::Mixture));
    }
    if mol.atoms.iter().any(|a| a.rad > 0)
        || mol.atoms.iter().map(|a| i32::from(a.chg)).sum::<i32>() != 0
    {
        return Err(keyed(Refusal::NotNeutralClosedShell));
    }
    let mut el = Vec::new();
    for (i, a) in mol.atoms.iter().enumerate() {
        let z = mzlab_mol::atomic_number(&a.el).filter(|z| BUILT.contains(z));
        el.push(z.ok_or_else(|| keyed(Refusal::UnsupportedElement(i as u32 + 1)))?);
    }
    super::fukui_3d_chem::valences_ok(&mol).map_err(keyed)?;
    let mut bonds = bond_rows(&mol);
    let mut first_h = Vec::new();
    for (i, a) in mol.atoms.iter().enumerate() {
        first_h.push(el.len());
        for _ in 0..a.h {
            bonds.extend([i as i64, el.len() as i64, 1]);
            el.push(1);
        }
    }
    let (tetra, double) = stereo(&mol, &first_h);
    let open = mol.stereo_sites().len() as i64 - (tetra.len() / 6 + double.len() / 5) as i64;
    let mut o = Out::default();
    o.raw("{\"schema\":\"fukui-drawn/1\"");
    list(&mut o, "el", el.iter().map(|&z| i64::from(z)));
    list(&mut o, "charge", mol.atoms.iter().map(|a| i64::from(a.chg)));
    list(&mut o, "bonds", bonds.into_iter());
    list(&mut o, "tetra", tetra.into_iter());
    list(&mut o, "double", double.into_iter());
    o.raw(",\"open_stereo\":").int(open.max(0));
    o.raw(",\"xy\":[");
    for (i, p) in mol.coords.iter().flat_map(|c| &c.xy).enumerate() {
        o.raw(if i > 0 { "," } else { "" })
            .num(p[0])
            .raw(",")
            .num(p[1]);
    }
    o.raw("]}");
    Ok(o.0)
}

#[cfg(test)]
#[path = "fukui_drawn_tests.rs"]
mod tests;
