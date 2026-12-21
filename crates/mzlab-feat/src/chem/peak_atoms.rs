//! `frag-atoms/1`: which atoms of a structure explain each peak of its MS2 spectrum, from the one-bond cleavages of `fragmenter` and the uncut molecule.
//! Every explanation within the tolerance is listed, never one chosen. With peaks paired directly and peaks shifted by the mass difference of an analog,
//! `regions` splits the atoms into kept, near the change and undecided. A hypothesis to judge, never a site. Same bytes in the `msngrafo` `.wasm`, the
//! app (`rpc` op `fragatoms`) and `mzlab-cli mol frag-atoms`.

use super::fragmenter::{fragment_molecule, whole_molecule, FragMatch};
use super::graph::Mol;
use crate::sortc::SortC;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{self, Out, Value};

/// Most peaks of one request (a cleaned library spectrum has at most 500).
const MAX_PEAKS: usize = 500;
/// Cleavable bonds taken at most, as in `structures`.
const MAX_BONDS: usize = 400;
/// Default tolerance (ppm) and the widest accepted.
const PPM: f64 = 10.0;
const PPM_MAX: f64 = 100.0;

/// One way to explain a peak: a piece of the molecule (or all of it), its ion form and the bond that is cut.
struct Explanation {
    atoms: Vec<usize>,
    bond: Option<(usize, usize)>,
    m: FragMatch,
}

struct Peak {
    mz: f64,
    shifted: bool,
    found: Vec<Explanation>,
}

/// The atoms split by what the paired peaks say about a change of the molecule.
struct Regions {
    kept: Vec<usize>,
    changed: Vec<usize>,
    undecided: Vec<usize>,
    conflict: bool,
}

fn bad() -> Error {
    Error::new("error.fragAtoms.request")
}

fn read_peaks(v: &Value) -> Result<Vec<Peak>> {
    let list = v.get("peaks").ok_or_else(bad)?.arr();
    if list.is_empty() || list.len() > MAX_PEAKS {
        return Err(bad());
    }
    list.iter()
        .map(|p| {
            let mz = p.get("mz").and_then(Value::f64).ok_or_else(bad)?;
            if !(mz.is_finite() && mz > 0.0) {
                return Err(bad());
            }
            let shifted = match p.get("kind").and_then(Value::str).unwrap_or("direct") {
                "direct" => false,
                "shifted" => true,
                _ => return Err(bad()),
            };
            Ok(Peak {
                mz,
                shifted,
                found: Vec::new(),
            })
        })
        .collect()
}

/// Adds to every peak the explanations the structure gives it: the pieces without a further loss first, then the closest m/z.
fn explain(mol: &Mol, smiles: &str, pol: &str, peaks: &mut [Peak], ppm: f64) -> Result<usize> {
    let mut mz: Vec<f64> = peaks.iter().map(|p| p.mz).collect();
    mz.sortc_by(f64::total_cmp);
    mz.dedup();
    let frag = fragment_molecule(smiles, pol, &mz, ppm, MAX_BONDS)
        .map_err(|_| Error::new("error.fragAtoms.request"))?;
    let whole = whole_molecule(mol, pol, &mz, ppm);
    let sides = frag
        .bonds
        .iter()
        .flat_map(|b| [(&b.frag1, b.atoms), (&b.frag2, b.atoms)])
        .filter_map(|(f, at)| f.as_ref().map(|f| (f, Some(at))))
        .chain([(&whole, None)]);
    for (side, bond) in sides {
        for m in &side.matches {
            for p in peaks.iter_mut().filter(|p| p.mz == m.peak) {
                p.found.push(Explanation {
                    atoms: side.atoms.clone(),
                    bond,
                    m: m.clone(),
                });
            }
        }
    }
    for p in peaks {
        p.found.sortc_by(|a, b| {
            (!a.m.loss.is_empty())
                .cmp(&!b.m.loss.is_empty())
                .then(a.m.ppm.abs().total_cmp(&b.m.ppm.abs()))
                .then(a.atoms.cmp(&b.atoms))
                .then(a.m.var.cmp(b.m.var))
        });
    }
    Ok(frag.bonds.len())
}

/// A direct peak is a piece the change left alone: the atoms common to all its explanations are kept (a peak any of whose explanations is a loss or the
/// whole molecule says nothing: the change may be in what was lost). A shifted peak carries the change: it lies in the atoms every shifted peak can hold.
fn regions(peaks: &[Peak], n: usize) -> Regions {
    let mut kept = vec![false; n];
    let mut near = vec![true; n];
    let mut any_shifted = false;
    for p in peaks.iter().filter(|p| !p.found.is_empty()) {
        if p.shifted {
            any_shifted = true;
            for (i, x) in near.iter_mut().enumerate() {
                *x &= p.found.iter().any(|e| e.atoms.contains(&i));
            }
        } else if p
            .found
            .iter()
            .all(|e| e.m.loss.is_empty() && e.bond.is_some())
        {
            for (i, x) in kept.iter_mut().enumerate() {
                *x |= p.found.iter().all(|e| e.atoms.contains(&i));
            }
        }
    }
    let pick = |f: &dyn Fn(usize) -> bool| (0..n).filter(|&i| f(i)).collect::<Vec<_>>();
    let mut changed = pick(&|i| any_shifted && near[i] && !kept[i]);
    let conflict = any_shifted && changed.is_empty();
    if changed.len() == n {
        changed.clear(); // every atom is still possible: nothing is known yet
    }
    let undecided = pick(&|i| !kept[i] && !changed.contains(&i));
    Regions {
        kept: pick(&|i| kept[i]),
        changed,
        undecided,
        conflict,
    }
}

fn ints(o: &mut Out, a: &[usize]) {
    o.raw("[");
    for (k, x) in a.iter().enumerate() {
        o.raw(if k > 0 { "," } else { "" }).int(*x as i64);
    }
    o.raw("]");
}

fn write_peak(o: &mut Out, p: &Peak) {
    o.raw("{\"mz\":").num(p.mz);
    o.raw(",\"kind\":")
        .str(if p.shifted { "shifted" } else { "direct" });
    o.raw(",\"explanations\":[");
    for (k, e) in p.found.iter().enumerate() {
        o.raw(if k > 0 { ",{\"atoms\":" } else { "{\"atoms\":" });
        ints(o, &e.atoms);
        o.raw(",\"bond\":");
        match e.bond {
            Some((a, b)) => ints(o, &[a, b]),
            None => {
                o.raw("null");
            }
        }
        o.raw(",\"formula\":").str(&e.m.formula);
        o.raw(",\"variant\":").str(e.m.var);
        o.raw(",\"theoretical_mz\":").num(e.m.mz_th);
        o.raw(",\"ppm\":").num(e.m.ppm).raw("}");
    }
    o.raw("]}");
}

/// The `frag-atoms/1` of a request `{"smiles", "polarity": 1|-1, "ppm": 10, "peaks": [{"mz", "kind": "direct"|"shifted"}]}`. The m/z are those of the
/// structure's own spectrum (for an analog, the library side of each pair). Atoms are numbered from 0 in the order of the SMILES. `regions` is null
/// without a shifted peak; a salt or a charged structure is not cut and says so in `warnings`.
pub fn frag_atoms_json(request: &str) -> Result<String> {
    let v = json::parse(request.as_bytes()).map_err(|_| bad())?;
    let smiles = v.get("smiles").and_then(Value::str).ok_or_else(bad)?.trim();
    let pol = match v.get("polarity").and_then(Value::f64) {
        Some(1.0) => "POS",
        Some(-1.0) => "NEG",
        _ => return Err(bad()),
    };
    let ppm = match v.get("ppm") {
        None => PPM,
        Some(x) => x.f64().ok_or_else(bad)?,
    };
    if !(ppm > 0.0 && ppm <= PPM_MAX) {
        return Err(bad());
    }
    let mut peaks = read_peaks(&v)?;
    let mut warning = None;
    let (mut atoms, mut bonds) = (0, 0);
    if smiles.split('.').filter(|p| !p.trim().is_empty()).count() > 1 {
        warning = Some("mixture");
    } else {
        let mol = Mol::parse(smiles)?;
        atoms = mol.atoms.len();
        if mol.atoms.iter().map(|a| a.charge).sum::<i32>() != 0 {
            warning = Some("charged");
        } else {
            bonds = explain(&mol, smiles, pol, &mut peaks, ppm)?;
        }
    }
    let split =
        (warning.is_none() && peaks.iter().any(|p| p.shifted)).then(|| regions(&peaks, atoms));
    if split.as_ref().is_some_and(|r| r.conflict) {
        warning = Some("conflict");
    }
    let mut o = Out::default();
    o.raw("{\"schema\":\"frag-atoms/1\",\"smiles\":")
        .str(smiles);
    o.raw(",\"polarity\":")
        .int(if pol == "POS" { 1 } else { -1 });
    o.raw(",\"ppm\":").num(ppm);
    o.raw(",\"atoms\":").int(atoms as i64);
    o.raw(",\"bonds\":").int(bonds as i64);
    o.raw(",\"peaks\":[");
    for (k, p) in peaks.iter().enumerate() {
        o.raw(if k > 0 { "," } else { "" });
        write_peak(&mut o, p);
    }
    o.raw("],\"regions\":");
    match &split {
        None => {
            o.raw("null");
        }
        Some(r) => {
            o.raw("{\"kept\":");
            ints(&mut o, &r.kept);
            o.raw(",\"changed\":");
            ints(&mut o, &r.changed);
            o.raw(",\"undecided\":");
            ints(&mut o, &r.undecided);
            o.raw("}");
        }
    }
    o.raw(",\"warnings\":[");
    if let Some(w) = warning {
        o.str(w);
    }
    o.raw("]}");
    Ok(o.0)
}

#[cfg(test)]
#[path = "peak_atoms_tests.rs"]
mod tests;
