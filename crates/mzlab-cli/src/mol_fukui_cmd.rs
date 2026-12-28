//! `mzlab-cli mol fukui REQUEST.json|- [--out PATH]`: the condensed Fukui indices of a 3D molfile as `fukui-fixed/1`, or of a drawing with the density maps as
//! `fukui-view/1` (`mzlab_chem::view`): the 3D gate first
//! (`mzlab_feat::chem::fukui_3d::gate`), then the GFN2-xTB single points of N, N+1 and N-1 on the geometry as it is (`mzlab_chem::fixed`).

use crate::Outcome;
use mzlab_core::error::Error;
use mzlab_core::json;

pub const HELP: &str = "mzlab-cli mol fukui: the condensed Fukui indices (f+, f0, f-) of a 3D structure or of a drawing, as JSON (fukui-fixed/1, fukui-view/1).

usage: mzlab-cli mol fukui REQUEST.json|- [--out PATH]

  REQUEST.json  {\"molfile\": \"...\", \"water\": false}: one 3D molfile (V2000 or V3000, or one SDF record) with every hydrogen listed as an atom;
                \"water\" (default false) turns on the implicit water of ALPB; - reads the standard input
                {\"drawn\": \"...\", \"water\": false}: a flat drawing (molfile, hydrogens optional) instead; mzLab builds the 3D shape with the drawn stereo
                and the answer is fukui-view/1; {\"molfile\": \"...\", \"map\": true} gives fukui-view/1 of your own 3D shape
                \"volume\": true or {\"step\": 0.25} adds the densities in space to fukui-view/1 (step in angstrom, 0.1 to 1)
  --out PATH    write there instead of the standard output

A 3D molfile is used as it is: nothing is added, repaired or optimized. A record that is not a neutral closed-shell
molecule of H, C, N, O, F, Si, P, S, Cl, Br or I, that has a flat stereo center or a twisted double bond, or that has wrong bonds, is refused with
the atom (1-based) to look at. The answer lists, for every atom in the order of the molfile (0-based \"i\"), the charges q of N, N-1 and N+1 electrons,
f_plus, f_zero and f_minus; \"energy_eh\" and \"scc\" give the three total energies and the iterations in the same order. A state that does not converge is an error.

fukui-view/1 is what the Reactivity tab of Draw shows: x, y, z turned to the plane of the picture, q, f_plus, f_zero and f_minus of every atom, the bonds,
and \"map\": the electron densities of f+ and f- summed along z (electrons per square angstrom, rows from the lowest y), each with a sum of 1 over the plane.
\"volume\", only on request: the signed densities of f+ and f- in electrons per cubic angstrom at n[0] x n[1] x n[2] points, x fastest, then y, then z. The first
point is \"origin\", in the same frame as x, y, z of the atoms; f0 is the mean of the two. At most 1000000 points: a larger box is refused.
For a drawing the shape is the one of lowest GFN2-xTB energy among up to 12 ETKDG conformers; \"open_stereo\" counts the stereo that the drawing leaves open.";

fn answer(text: &str) -> Result<String, Error> {
    let bad = || Error::new("error.fukui.request");
    let v = json::parse(text.as_bytes()).map_err(|_| bad())?;
    let water = match v.get("water") {
        None => false,
        Some(w) if w.is_null() => false,
        Some(w) => w.bool().ok_or_else(bad)?,
    };
    let field = |k: &str| v.get(k).and_then(json::Value::str);
    let map = v.get("map").and_then(json::Value::bool).unwrap_or(false);
    let volume = v
        .get("volume")
        .filter(|x| !x.is_null() && x.bool() != Some(false));
    if field("drawn").is_some() || map || volume.is_some() {
        // The gate answers with the atoms the engine takes; the water choice and the volume go in beside them.
        let gate = mzlab_feat::chem::fukui_3d::gate_json(text)?;
        let atoms = gate.strip_prefix('{').unwrap_or_default();
        let mut request = json::Out::default();
        request.raw(if water { "{\"water\":true," } else { "{" });
        if let Some(x) = volume {
            request.raw("\"volume\":");
            json::write_value(&mut request, x);
            request.raw(",");
        }
        return mzlab_chem::view::fukui_view_json(request.raw(atoms).0.as_str());
    }
    let molfile = field("molfile").ok_or_else(bad)?;
    let (el, xyz) = mzlab_feat::chem::fukui_3d::gate(molfile)?;
    mzlab_chem::fixed::fukui_fixed_json(&el, &xyz, water)
}

pub fn run(args: Vec<String>) -> Outcome {
    crate::emit::request(args, HELP, "mol fukui", |text| {
        answer(text).map_err(|e| Outcome::fail_error(&e))
    })
}

#[cfg(test)]
#[path = "mol_fukui_cmd_tests.rs"]
mod tests;
