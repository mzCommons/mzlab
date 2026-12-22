//! `mzlab-cli mol measure REQUEST.json|- [--out PATH]`: the `descriptors/1` of a drawing (Crippen logP and MR, TPSA, donors, acceptors,
//! rotatable bonds, average weight and the `analysis/1` of the formula), the bytes of `mzlab_feat::chem::descriptors::descriptors_json`, the
//! function mzDraw, the molkit `.wasm` and the app call.

use crate::Outcome;

pub const HELP: &str = "mzlab-cli mol measure: logP, MR, TPSA, H-bond donors and acceptors, rotatable bonds, average weight and the formula analysis of a drawn structure, as JSON (descriptors/1).

usage: mzlab-cli mol measure REQUEST.json|- [--out PATH]

  REQUEST.json  {\"molfile\": \"...\"}: the V2000 or V3000 molfile of the drawing; - reads the standard input
                optional \"sidebar\": true adds DBE, neutral nitrogen rule and neutral form for a simple ion
  --out PATH    write there instead of the standard output

The answer is {\"schema\": \"descriptors/1\", \"logp\", \"mr\" (Wildman-Crippen), \"tpsa\" (Ertl, N and O), \"hbd\", \"hba\", \"rotors\",
\"mw\" (conventional atomic weights, null when an element has none), \"analysis\": {the analysis/1 of mol anal}}, 4 decimals.
Over 2000 atoms is exit 1 (error.descr.tooBig); a file that is no molfile is exit 4 (error.descr.molfile). Theory for the drawn structure:
nothing is fitted to data.";

pub fn run(args: Vec<String>) -> Outcome {
    crate::emit::request(args, HELP, "mol measure", |text| {
        mzlab_feat::chem::descriptors::descriptors_json(text).map_err(|e| Outcome::fail_error(&e))
    })
}

#[cfg(test)]
#[path = "mol_measure_cmd_tests.rs"]
mod tests;
