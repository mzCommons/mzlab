//! `mzlab-cli ion glycan MZ [--spectrum FILE|-] [--set NAME=VALUE...]`: the glycan compositions that fit an m/z and what the MS2 peaks say about each. The
//! `glycan/1` document of `mzlab_core::glycan`, byte for byte what the page and the app answer.

use std::path::PathBuf;

use mzlab_core::glycan::route;
use mzlab_core::json::Out;

use crate::plain::peaks_in::{peaks, text};
use crate::Outcome;

/// The names `--set` takes, true = a number.
const NAMES: [(&str, bool); 10] = [
    ("adducts", false),
    ("deriv", false),
    ("end", false),
    ("residues", false),
    ("tol", true),
    ("unit", false),
    ("ms2_tol", true),
    ("ms2_unit", false),
    ("minrel", true),
    ("max", true),
];

pub const HELP: &str = "mzlab-cli ion glycan: the glycan compositions that fit an m/z, as JSON (candidates and evidence, never a structure).

usage: mzlab-cli ion glycan (MZ [--spectrum FILE|-] [--set NAME=VALUE...] | --request REQUEST.json) [--json] [--out PATH]

  MZ             the m/z of the precursor (the monoisotopic peak)
  --spectrum F   its MS2 peaks (- = standard input), at most 5000: one `mz intensity` pair per line, or the spectrum/1 JSON of `mzlab-cli spectrum get`
  --set NAME=V   adducts ([M+H]+; several with commas, one polarity: [M+H]+,[M+Na]+,[M+2H]2+), deriv (native|permethylated|peracetylated),
                 end (the reducing end: free|reduced|2-AB|2-AA|PA|procainamide|RFMS; a label only on native glycans),
                 residues (Hex:0-12,HexNAc:0-10,dHex:0-5,NeuAc:0-5,NeuGc:0-5; also Pent, HexA, Kdn, HexN, Sulf, Phos; only the ones named are looked for),
                 tol (5) and unit (ppm|mda) of the precursor, ms2_tol (10) and ms2_unit of the fragments, minrel (1: peaks under that % of the base
                 peak are left out), max (20 candidates listed, up to 200)
  --request F    a whole request object (the JSON `mzlab/web/rust-glycan.js` sends; the other options are then not read)
  --json         the only format (accepted so that the command reads like the others)
  --out PATH     write there instead of the standard output

The answer is `glycan/1`: {settings, assumptions, status (none|single|ambiguous|contradicted), among (residues_searched), n_found, n_leading, truncated, ms2, candidates: [{name, counts,
formula, adduct, err_ppm, composition: {confidence (fragments|partial|mass_only|contradicted), same_formula, shown, not_shown, against, explained_share},
structure: {confidence (always unresolved), open, class_hints, wurcs}, fragments}]}. Exit codes: 0 also with no candidate; 2 a bad option, number or
request; 4 a file that cannot be read; 6 --out.
A `single` is the only composition among the residues searched, not the only one possible: a residue that you do not name is never proposed.";

/// `(request, --out)`.
fn parse(args: Vec<String>) -> Result<(String, Option<PathBuf>), Outcome> {
    let (mut mz, mut out, mut req) = (None, None, None);
    let mut j = Out::default();
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--help" | "-h" => return Err(Outcome::ok(format!("{HELP}\n").into_bytes())),
            "--json" => continue,
            "--out" | "--request" | "--spectrum" | "--set" => {}
            o if o.starts_with("--") => return Err(Outcome::fail(&format!("unknown option {o}"))),
            _ if mz.is_none() => {
                let n = a.trim().parse::<f64>().ok().filter(|n| n.is_finite());
                mz = Some(n.ok_or_else(|| Outcome::fail("ion glycan needs an m/z"))?);
                continue;
            }
            _ => return Err(Outcome::fail("ion glycan takes one m/z")),
        }
        let v = it
            .next()
            .ok_or_else(|| Outcome::fail(&format!("{a} needs a value")))?;
        match a.as_str() {
            "--out" => out = Some(PathBuf::from(v)),
            "--request" => req = Some(v),
            "--spectrum" => {
                j.raw(",\"peaks\":[");
                for (i, (m, y)) in peaks(&text(&v)?)?.iter().enumerate() {
                    j.raw(if i > 0 { "," } else { "" }).floats(&[*m, *y]);
                }
                j.raw("]");
            }
            _ => set(&mut j, &v)?,
        }
    }
    if let Some(p) = req {
        return Ok((text(&p)?, out));
    }
    let mz = mz.ok_or_else(|| Outcome::fail("ion glycan needs an m/z (or --request)"))?;
    let mut r = Out::default();
    r.raw("{\"mz\":").num(mz).raw(&j.0).raw("}");
    Ok((r.0, out))
}

fn set(j: &mut Out, s: &str) -> Result<(), Outcome> {
    let (k, v) = s
        .split_once('=')
        .ok_or_else(|| Outcome::fail("--set needs NAME=VALUE"))?;
    let Some((_, number)) = NAMES.iter().find(|n| n.0 == k) else {
        return Err(Outcome::fail(&format!(
            "--set {k} is not a glycan setting (see --help)"
        )));
    };
    j.raw(",").str(k).raw(":");
    if *number {
        let n = v.trim().parse::<f64>().ok().filter(|n| n.is_finite());
        j.num(n.ok_or_else(|| Outcome::fail(&format!("--set {k} needs a number")))?);
    } else if k == "adducts" {
        j.raw("[");
        for (i, a) in v.split(',').enumerate() {
            j.raw(if i > 0 { "," } else { "" }).str(a.trim());
        }
        j.raw("]");
    } else {
        j.str(v);
    }
    Ok(())
}

pub fn run(args: Vec<String>) -> Outcome {
    let (r, out) = match parse(args) {
        Ok(p) => p,
        Err(o) => return o,
    };
    match route(&r) {
        Ok(j) => crate::emit(format!("{j}\n"), &out),
        Err(e) => Outcome::fail_error(&e),
    }
}

#[cfg(test)]
#[path = "ion_glycan_cmd_tests.rs"]
mod tests;
