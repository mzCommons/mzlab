//! `spectrum residual A [B]`: the MS2 spectrum of side A minus the scaled reference of side B, both at nominal mass (`residual/1`). The sides are selected
//! as `spectrum compare` selects them; the pairs, the scale and the classes are `mzlab_lib::specresid`, the function the site and the app call.

use mzlab_core::json::{parse, Value};

use super::compare_cmd::{text_of_value, two};
use crate::Outcome;

pub const HELP: &str = "mzlab-cli spectrum residual: an MS2 spectrum minus a scaled reference, what the reference leaves unexplained (residual/1).

usage: mzlab-cli spectrum residual A [B] (--a-rt MIN|A,B | --a-scan NO) (--b-rt MIN|A,B | --b-scan NO) [--a-precursor MZ] [--b-precursor MZ] [--a-mz-offset DA|auto:MZ[@RT]] [--b-mz-offset DA|auto:MZ[@RT]] [--a-sample ID] [--b-sample ID] [--ms-level N] [--polarity +|-] [--set NAME=VALUE,..] [--out PATH]

  A [B]        side A is the spectrum, side B the reference taken off it (B defaults to A); the selection flags are those of `spectrum compare`
  --set        tol (Da between two bin centers, default 0), shared_ratio (default 2: a paired peak of A above that many times the scaled
               reference is shared and keeps the excess), min_left (default 0.2: under that share left, no search of the remainder is offered),
               shift (Da; default the nominal precursor difference when the precursors differ), scale (fixed instead of fitted), ce_tol (eV)
  --out PATH   write there instead of the standard output

A peak of A pairs with one of B at the same bin or shifted by the precursor difference (a parent against its product). The scale is the least
squares of the pairs near the median ratio. Each peak of A is explained, shared or left; the document gives the remainder of each peak, the share
of A left and the warnings of `spectrum compare`. Fragment ratios depend on the instrument and the collision energy.";

pub fn residual(args: Vec<String>) -> Outcome {
    two(
        args,
        "residual",
        HELP,
        mzlab_lib::specresid::residual_text,
        notes,
    )
}

/// The stderr lines: the scale and the share left with their evidence, and each warning as the catalogue says it.
fn notes(doc: &str) -> String {
    let Ok(v) = parse(doc.as_bytes()) else {
        return String::new();
    };
    let num =
        |x: Option<&Value>, k: &str| x.and_then(|x| x.get(k)).and_then(Value::f64).unwrap_or(0.0);
    let (sc, sh) = (v.get("scale"), v.get("shift"));
    let src = |x: Option<&Value>| {
        x.and_then(|x| x.get("source"))
            .and_then(Value::str)
            .unwrap_or("")
            .to_string()
    };
    let mut s = format!(
        "note: scale {} ({}, {} pairs used of {}), shift {} Da ({})\n",
        num(sc, "value"),
        src(sc),
        num(sc, "pairs_used"),
        num(Some(&v), "n_pairs"),
        num(sh, "da"),
        src(sh)
    );
    let c = v.get("counts");
    s += &format!(
        "note: {} explained, {} shared, {} left; {} of the intensity left\n",
        num(c, "explained"),
        num(c, "shared"),
        num(c, "left"),
        num(Some(&v), "left_fraction")
    );
    for w in v.get("warnings").map_or(&[][..], Value::arr) {
        let key = w.get("key").and_then(Value::str).unwrap_or("");
        let par = w
            .entries()
            .iter()
            .filter(|(k, _)| k != "key")
            .map(|(k, x)| (k.clone(), text_of_value(x)))
            .collect();
        s += &format!("warning: {}\n", crate::error_text::notice_text(key, par));
    }
    s
}
