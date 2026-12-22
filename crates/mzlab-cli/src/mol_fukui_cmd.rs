//! `mzlab-cli mol fukui REQUEST.json|- [--out PATH]`: the condensed Fukui indices of a 3D molfile as `fukui-fixed/1`: the 3D gate first
//! (`mzlab_feat::chem::fukui_3d::gate`), then the GFN2-xTB single points of N, N+1 and N-1 on the geometry as it is (`mzlab_chem::fixed`).

use crate::Outcome;
use mzlab_core::error::Error;
use mzlab_core::json;

pub const HELP: &str = "mzlab-cli mol fukui: the condensed Fukui indices (f+, f0, f-) of a 3D structure, as JSON (fukui-fixed/1).

usage: mzlab-cli mol fukui REQUEST.json|- [--out PATH]

  REQUEST.json  {\"molfile\": \"...\", \"water\": false}: one 3D molfile (V2000 or V3000, or one SDF record) with every hydrogen listed as an atom;
                \"water\" (default false) turns on the implicit water of ALPB; - reads the standard input
  --out PATH    write there instead of the standard output

The geometry is used as it is: nothing is added, repaired or optimized, and mzLab builds no 3D shape here. A record that is not a neutral closed-shell
molecule of H, C, N, O, F, Si, P, S, Cl, Br or I, that has a flat stereo center or a twisted double bond, or that has wrong bonds, is refused with
the atom (1-based) to look at. The answer lists, for every atom in the order of the molfile (0-based \"i\"), the charges q of N, N-1 and N+1 electrons,
f_plus, f_zero and f_minus; \"energy_eh\" and \"scc\" give the three total energies and the iterations in the same order. A state that does not converge is an error.";

fn answer(text: &str) -> Result<String, Error> {
    let bad = || Error::new("error.fukui.request");
    let v = json::parse(text.as_bytes()).map_err(|_| bad())?;
    let molfile = v
        .get("molfile")
        .and_then(json::Value::str)
        .ok_or_else(bad)?;
    let water = match v.get("water") {
        None => false,
        Some(w) if w.is_null() => false,
        Some(w) => w.bool().ok_or_else(bad)?,
    };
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
