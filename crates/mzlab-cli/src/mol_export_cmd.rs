//! `mzlab-cli mol export MOLFILE|- [--set format=sdf|mol] [--set ion=ADDUCT] [--set name=TEXT] [--set delta=[ATOM:]DELTA] [--out PATH]`: the drawing as a plain
//! molfile or SDF (`sdf/1`), byte for byte the «Export» MOL/SDF of the Draw page and of the app.

use crate::argv::split;
use crate::Outcome;

pub const HELP: &str = "mzlab-cli mol export: a drawing as a plain .mol or .sdf file (sdf/1).

usage: mzlab-cli mol export MOLFILE|- [--set NAME=VALUE...] [--out PATH]

  MOLFILE        a V2000 or V3000 molfile (- reads the standard input)
  --set format   sdf (default: one record per connected structure, with data items) or mol (the whole drawing in one record)
  --set ion      none (default) or an adduct: [M+H]+ [M+NH4]+ [M+Na]+ [M+K]+ [M-H]- [M+Cl]- [M+HCOO]-
  --set name     the title line of every record (default empty)
  --set delta    the delta of the brackets of a partial structure: +O, or ATOM:+O (an atom of the structure, from 1; default 1), more than one
                 separated by \";\"; an .mol has no place for it
  --out PATH     write there instead of the standard output

Every SDF record has the data items MZLAB_FORMULA, MZLAB_EXACT_MASS, MZLAB_ION and MZLAB_MZ (the adduct of a neutral structure, or
\"drawn\" for a charged one; none without an ion) and MZLAB_HASH (the mol2: id of the structure). A structure with a
delta has the numbers of structure plus delta, and MZLAB_DELTA in place of the hash. V2000, or V3000 above 999 atoms or
bonds or with enhanced-stereo groups. The m/z is a candidate to look for, not an identification.";

const NAMES: [&str; 4] = ["format", "ion", "name", "delta"];

/// `+O`, `3:+O`, `1:+O; 7:-2H` as the deltas of `sdf::export`.
fn deltas(text: &str) -> Vec<(usize, String)> {
    text.split(';')
        .map(str::trim)
        .filter(|d| !d.is_empty())
        .map(|d| match d.split_once(':') {
            Some((a, t)) => (a.trim().parse().unwrap_or(0), t.trim().to_string()),
            None => (1, d.to_string()),
        })
        .collect()
}

pub fn run(args: Vec<String>) -> Outcome {
    let a = match split(args, HELP, &[("--set", "NAME=VALUE")]) {
        Ok(a) => a,
        Err(o) => return o,
    };
    let mut set = ["sdf", "none", "", ""].map(String::from);
    let sets = match a.sets() {
        Ok(s) => s,
        Err(o) => return o,
    };
    for (k, v) in sets {
        match NAMES.iter().position(|n| *n == k) {
            Some(i) => set[i] = v,
            None => {
                let e = format!("unknown --set name {k} (format, ion, name, delta)");
                return Outcome::fail(&e);
            }
        }
    }
    let [src] = a.pos.as_slice() else {
        return Outcome::fail("mol export needs one molfile (or - for the standard input)");
    };
    let text = match crate::emit::text_in(src) {
        Ok(t) => t,
        Err(e) => return Outcome::fail(&e),
    };
    match mzlab_feat::chem::sdf::export(&text, &set[0], &set[1], &set[2], &deltas(&set[3])) {
        Ok(t) => crate::emit(t, &a.out),
        Err(e) => Outcome::fail_error(&e),
    }
}

#[cfg(test)]
#[path = "mol_export_tests.rs"]
mod tests;
