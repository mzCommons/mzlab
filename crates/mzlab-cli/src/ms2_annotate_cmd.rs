//! `mzlab-cli ms2 annotate FORMULA --spectrum FILE|- [options]`: the formula of each MS2 peak as a sub-formula of the precursor, the loss against the precursor or a
//! picked peak, with the cuts that keep noise out. The `ms2-annot/1` document of `mzlab_core::composition::annot_route`, byte for byte what the page and the app answer.

use std::path::PathBuf;

use mzlab_core::composition::annot::Parity;
use mzlab_core::composition::annot_route::{run, Reference, Request};

use crate::plain::peaks_in::{analyzer, peaks, text};
use crate::Outcome;

pub const HELP: &str = "mzlab-cli ms2 annotate: the formula of every peak of an MS2 spectrum, as JSON (candidates and evidence, never an identification).

usage: mzlab-cli ms2 annotate (FORMULA --spectrum FILE|- [--adduct A] [--tol N] [--unit ppm|mda] [--res hr|lr] [--analyzer A] [--max N] [--elements L] [--dbe A,B] [--ee all|even|odd] [--sn N] [--minrel P] [--ref R] [--ref-formula F] [--tag TEXT] | --request REQUEST.json) [--json] [--out PATH]

  FORMULA        the neutral formula of the precursor (`C13H21NO3`; `\"C13H21NO3 [M+H]+\"` is read too)
  --spectrum F   the MS2 peaks (- = standard input), at most 5000: one `mz intensity` pair per line, or the spectrum/1 JSON of `mzlab-cli spectrum get`
  --adduct A     the adduct of the precursor (default [M+H]+); a fragment keeps 1 to all of its charges
  --tol N        tolerance (default: the one of --res; else the one of the analyzer: FTMS 5 ppm, TOFMS and ASTMS 10 ppm, ITMS, TQMS, SQMS and QQQ 300 mDa; else 5 ppm)
  --unit U       ppm (default) or mda, the unit of --tol
  --res R        hr (5 ppm) or lr (300 mDa): the tolerance when --tol is not given
  --analyzer A   the analyzer of the spectrum, as `mzlab-cli spectrum get` names it (default: the one in the spectrum/1 document of --spectrum)
  --max N        candidates per peak, 1 to 20 (5)
  --elements L   limits on the fragments, `C:1-20,N:0-2,Cl:0` (a fragment never has more atoms than the precursor)
  --dbe A,B      DBE window of the fragment ions (-0.5,100); SF5- and OSF5- pass 2 below it
  --ee P         electron parity of the fragments: all (default), even or odd
  --sn N         a peak under N x the median intensity is noise (0 = off)
  --minrel P     a peak under P % of the base peak is noise (0 = off)
  --ref R        the reference of the losses: precursor (default), index=I (the I-th peak, from 0) or mz=X (the nearest peak within 0.5 Da)
  --ref-formula F  the ion formula of the reference when it is a peak (default: its best candidate)
  --tag TEXT     written back in the answer as a string
  --request F    a whole request object (the JSON `mzlab/web/rust-ms2annot.js` sends; FORMULA and --spectrum are then not given and the other options are not read)
  --json         the only format (accepted so that the command reads like the others)
  --out PATH     write there instead of the standard output

The answer is `ms2-annot/1`: {tag, key, precursor, ref, settings, counts, peaks: [{i, mz, y, status (ok|noise|unassigned), delta, hint, cands: [{formula, mz,
err_ppm, err_mda, dbe, ee, loss}]}]}. `settings.analyzer` is written when the analyzer chose the tolerance.
A peak that no sub-formula inside the limits explains is `unassigned` and has no formula. With a precursor of charge 2 or
more each candidate also says its `charge`, and a loss is given only between ions of one charge. Exit codes: 2 a bad option,
number or request; 4 a file that cannot be read; 6 --out.";

/// A number option: the refusal names it, where the one of the request reader cannot.
fn number(name: &str, v: String) -> Result<f64, Outcome> {
    v.parse::<f64>()
        .ok()
        .filter(|n| n.is_finite() && *n >= 0.0)
        .ok_or_else(|| Outcome::fail(&format!("{name} needs a number from 0 up")))
}

fn reference(v: &str) -> Result<Reference, Outcome> {
    match v.split_once('=') {
        None if v == "precursor" => Ok(Reference::Precursor),
        Some(("index", n)) => n
            .parse()
            .map(Reference::Index)
            .map_err(|_| Outcome::fail("--ref index=I needs a whole number")),
        Some(("mz", n)) => n
            .parse()
            .map(Reference::Mz)
            .map_err(|_| Outcome::fail("--ref mz=X needs a number")),
        _ => Err(Outcome::fail("--ref is precursor, index=I or mz=X")),
    }
}

/// The options that only fill a field of the request; false when `name` is not one of them.
fn set(r: &mut Request, name: &str, v: String) -> Result<bool, Outcome> {
    match name {
        "--adduct" => r.adduct = v,
        "--max" => {
            r.max = mzlab_core::composition::annot_route::whole(number(name, v)?)
                .ok_or_else(|| Outcome::fail("--max is a whole number from 1 to 20"))?
        }
        "--elements" => r.elements = v,
        "--dbe" => {
            let p: Result<Vec<f64>, _> = v.split(',').map(|x| x.trim().parse()).collect();
            let Some((lo, hi)) = p.ok().and_then(|p| match p[..] {
                [lo, hi] => Some((lo, hi)),
                _ => None,
            }) else {
                return Err(Outcome::fail("--dbe needs MIN,MAX"));
            };
            r.dbe = (lo, hi);
        }
        "--ee" => {
            r.parity = match v.as_str() {
                "all" => Parity::All,
                "even" => Parity::Even,
                "odd" => Parity::Odd,
                _ => return Err(Outcome::fail("--ee is all, even or odd")),
            }
        }
        "--res" => match v.as_str() {
            "hr" | "lr" => r.lr = Some(v == "lr"),
            _ => return Err(Outcome::fail("--res is hr or lr")),
        },
        "--analyzer" => r.analyzer = v,
        "--sn" => r.sn = number(name, v)?,
        "--minrel" => r.minrel = number(name, v)?,
        "--ref" => r.reference = reference(&v)?,
        "--ref-formula" => r.ref_formula = v,
        "--tag" => {
            let mut o = mzlab_core::json::Out::default();
            o.str(&v);
            r.tag = o.0;
        }
        _ => return Ok(false),
    }
    Ok(true)
}

fn parse(args: Vec<String>) -> Result<(Request, Option<PathBuf>), Outcome> {
    let (mut r, mut out, mut pos, mut spec, mut req) = (Request::default(), None, None, None, None);
    let (mut tol, mut ppm) = (None, true);
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--help" | "-h" => return Err(Outcome::ok(format!("{HELP}\n").into_bytes())),
            "--json" => continue,
            o if o.starts_with("--") => {}
            _ if pos.is_none() => {
                pos = Some(a);
                continue;
            }
            _ => return Err(Outcome::fail("ms2 annotate takes one formula")),
        }
        let v = it
            .next()
            .ok_or_else(|| Outcome::fail(&format!("{a} needs a value")))?;
        match a.as_str() {
            "--out" => out = Some(PathBuf::from(v)),
            "--spectrum" => spec = Some(v),
            "--request" => req = Some(v),
            "--tol" => tol = Some(number(&a, v)?),
            "--unit" => match v.as_str() {
                "ppm" | "mda" => ppm = v == "ppm",
                _ => return Err(Outcome::fail("--unit is ppm or mda")),
            },
            _ if set(&mut r, &a, v)? => {}
            _ => return Err(Outcome::fail(&format!("unknown option {a}"))),
        }
    }
    if let Some(p) = req {
        return Ok((
            Request::from_json(&text(&p)?).map_err(|e| Outcome::fail_error(&e))?,
            out,
        ));
    }
    r.formula = pos.ok_or_else(|| {
        Outcome::fail("ms2 annotate needs a formula and --spectrum (or --request)")
    })?;
    let doc = text(&spec.ok_or_else(|| Outcome::fail("ms2 annotate needs --spectrum"))?)?;
    r.peaks = peaks(&doc)?;
    if r.analyzer.is_empty() {
        r.analyzer = analyzer(&doc).unwrap_or_default();
    }
    r.tol = tol.map(|t| (t, ppm));
    Ok((r, out))
}

pub fn run_cmd(args: Vec<String>) -> Outcome {
    let (r, out) = match parse(args) {
        Ok(p) => p,
        Err(o) => return o,
    };
    match run(&r) {
        Ok(j) => crate::emit(format!("{j}\n"), &out),
        Err(e) => Outcome::fail_error(&e),
    }
}

#[cfg(test)]
#[path = "ms2_annotate_cmd_tests.rs"]
mod tests;
