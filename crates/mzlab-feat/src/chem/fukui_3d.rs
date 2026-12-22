//! Geometry gate for the Fukui kernel: a 3D molfile becomes the atom list of `fukui`, or a refusal that names the reason.
//! Atom ids are the 1-based record order, so charges from any solver map back to the file. Nothing is repaired or guessed.

use super::fukui::Atom;
use mzlab_mol::Mol;

/// Heaviest element with GFN2 parameters (Rn).
const MAX_Z: u16 = 86;
/// Bonded atoms outside this range (angstrom) mean a wrong bond or a wrong unit.
const BOND_RANGE: (f64, f64) = (0.6, 3.2);
/// Non-bonded atoms closer than this overlap.
const CLASH: f64 = 0.5;

#[derive(Debug, PartialEq)]
pub(super) enum Error {
    Parse,
    /// More than one connected piece: charges and spin would be ambiguous.
    Mixture,
    /// No coordinates, or all atoms in the plane z = 0 (a 2D drawing).
    NotThreeD,
    /// Implicit hydrogens: the 3D record must list every H as an atom.
    ImplicitHydrogen(u32),
    /// Charged atoms that do not sum to zero, or unpaired electrons: the neutral reference must be a closed shell.
    NotNeutralClosedShell,
    UnsupportedElement(u32),
    /// Atom (1-based) with a bond length outside the plausible range.
    BondLength(u32),
    Overlap(u32),
    NonFinite,
    /// More than one SDF record: the atom map would be ambiguous.
    SeveralRecords,
    /// Atom (1-based) whose hydrogen count or charge is not that of a neutral closed-shell form (wrong protonation, zwitterion).
    Protonation(u32),
    /// Atom (1-based) of a stereo centre or double bond that the coordinates do not fix (flat centre, twisted double bond).
    StereoAmbiguous(u32),
}

/// The gate for callers outside the crate: atomic numbers and coordinates (angstrom) of a record that passed every check, or the refusal as an
/// error key (`error.fukui.*`, the 1-based atom in `atom` where one atom is to blame). The solver gets the geometry as it is.
pub fn gate(molfile: &str) -> Result<(Vec<u8>, Vec<[f64; 3]>), mzlab_core::error::Error> {
    let atoms = prepare(molfile).map_err(keyed)?;
    Ok((
        atoms.iter().map(|a| a.atomic_number).collect(),
        atoms.iter().map(|a| a.xyz_angstrom).collect(),
    ))
}

/// The refusal as an error key, with the 1-based atom where one atom is to blame.
pub(super) fn keyed(e: Error) -> mzlab_core::error::Error {
    use mzlab_core::error::Error as E;
    match e {
        Error::Parse => E::new("error.fukui.parse"),
        Error::Mixture => E::new("error.fukui.mixture"),
        Error::NotThreeD => E::new("error.fukui.notThreeD"),
        Error::ImplicitHydrogen(a) => E::new("error.fukui.implicitHydrogen").with("atom", a),
        Error::NotNeutralClosedShell => E::new("error.fukui.notNeutral"),
        Error::UnsupportedElement(a) => E::new("error.fukui.element").with("atom", a),
        Error::BondLength(a) => E::new("error.fukui.bondLength").with("atom", a),
        Error::Overlap(a) => E::new("error.fukui.overlap").with("atom", a),
        Error::NonFinite => E::new("error.fukui.nonFinite"),
        Error::SeveralRecords => E::new("error.fukui.severalRecords"),
        Error::Protonation(a) => E::new("error.fukui.protonation").with("atom", a),
        Error::StereoAmbiguous(a) => E::new("error.fukui.stereo").with("atom", a),
    }
}

/// `fukui-gate/1` of a request `{"molfile": "..."}`: the atomic numbers `el` and the coordinates `xyz` (x, y, z in angstrom per atom, flat) of a record
/// that passed the gate, as the page hands them to the solver (`.wasm` `chem`, `fukui_view`), and its `bonds` for the picture (rows of atom, atom, order); a refusal is the `error.fukui.*` key of `gate`.
/// A request `{"drawn": "..."}` holds a flat drawing instead: `fukui-drawn/1` (`fukui_drawn`), for `fukui_view`.
pub fn gate_json(request: &str) -> Result<String, mzlab_core::error::Error> {
    use mzlab_core::json::{self, Out};
    let bad = || mzlab_core::error::Error::new("error.fukui.request");
    let v = json::parse(request.as_bytes()).map_err(|_| bad())?;
    if let Some(drawn) = v.get("drawn").and_then(json::Value::str) {
        return super::fukui_drawn::drawn_json(drawn);
    }
    let molfile = v
        .get("molfile")
        .and_then(json::Value::str)
        .ok_or_else(bad)?;
    let (el, xyz) = gate(molfile)?;
    let mut o = Out::default();
    o.raw("{\"schema\":\"fukui-gate/1\",\"el\":[");
    for (i, z) in el.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" }).int(i64::from(*z));
    }
    o.raw("],\"xyz\":[");
    for (i, v) in xyz.iter().flatten().enumerate() {
        o.raw(if i > 0 { "," } else { "" }).num(*v);
    }
    o.raw("]");
    // The bonds are for the picture only: the engine does not read them.
    let mol = Mol::from_molfile(molfile).map_err(|_| keyed(Error::Parse))?;
    let bonds = super::fukui_drawn::bond_rows(&mol);
    super::fukui_drawn::list(&mut o, "bonds", bonds.into_iter());
    o.raw("}");
    Ok(o.0)
}

pub(super) fn prepare(molfile: &str) -> Result<Vec<Atom>, Error> {
    let records = molfile
        .split("$$$$")
        .filter(|r| !r.trim().is_empty())
        .count();
    if records > 1 {
        return Err(Error::SeveralRecords);
    }
    let mol = Mol::from_molfile(molfile).map_err(|_| Error::Parse)?;
    if mol.piece_members().len() > 1 {
        return Err(Error::Mixture);
    }
    let xyz: Vec<[f64; 3]> = match &mol.coords {
        Some(c) if c.dim == 3 && c.xy.len() == mol.atoms.len() => {
            c.xy.iter().map(|r| [r[0], r[1], r[2]]).collect()
        }
        _ => return Err(Error::NotThreeD),
    };
    if xyz.iter().flatten().any(|v| !v.is_finite()) {
        return Err(Error::NonFinite);
    }
    let mut out = Vec::with_capacity(mol.atoms.len());
    let mut charge = 0_i32;
    for (i, a) in mol.atoms.iter().enumerate() {
        let id = i as u32 + 1;
        if a.h > 0 {
            return Err(Error::ImplicitHydrogen(id));
        }
        if a.rad > 0 {
            return Err(Error::NotNeutralClosedShell);
        }
        charge += i32::from(a.chg);
        let z = mzlab_mol::atomic_number(&a.el)
            .filter(|z| (1..=MAX_Z).contains(z))
            .ok_or(Error::UnsupportedElement(id))?;
        out.push(Atom {
            id,
            atomic_number: z as u8,
            xyz_angstrom: xyz[i],
        });
    }
    if charge != 0 {
        return Err(Error::NotNeutralClosedShell);
    }
    let dist = |i: usize, j: usize| {
        let (p, q) = (xyz[i], xyz[j]);
        ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2)).sqrt()
    };
    for b in &mol.bonds {
        let d = dist(b.a as usize, b.b as usize);
        if d < BOND_RANGE.0 || d > BOND_RANGE.1 {
            return Err(Error::BondLength(b.a + 1));
        }
    }
    for i in 0..xyz.len() {
        for j in i + 1..xyz.len() {
            if dist(i, j) < CLASH {
                return Err(Error::Overlap(i as u32 + 1));
            }
        }
    }
    super::fukui_3d_chem::check(&mol, &xyz)?;
    Ok(out)
}

#[cfg(test)]
#[path = "fukui_3d_tests.rs"]
mod tests;
