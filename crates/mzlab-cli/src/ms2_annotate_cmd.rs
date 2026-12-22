//! `mzlab-cli ms2 annotate FORMULA --spectrum FILE|- [options]`: the formula of each MS2 peak as a sub-formula of the precursor, the loss against the precursor or a
//! picked peak, with the cuts that keep noise out. The `ms2-annot/1` document of `mzlab_core::composition::annot_route`, byte for byte what the page and the app answer.

use std::path::PathBuf;

use mzlab_core::composition::annot::Parity;
use mzlab_core::composition::annot_route::{run, Reference, Request};

use crate::Outcome;

pub const HELP: &str = "mzlab-cli ms2 annotate: the formula of every peak of an MS2 spectrum, as JSON (candidates and evidence, never an identification).

usage: mzlab-cli ms2 annotate (FORMULA --spectrum FILE|- [--adduct A] [--tol N] [--unit ppm|mda] [--res hr|lr] [--max N] [--elements L] [--dbe A,B] [--ee all|even|odd] [--sn N] [--minrel P] [--ref R] [--ref-formula F] [--tag TEXT] | --request REQUEST.json) [--json] [--out PATH]

  FORMULA        the neutral formula of the precursor (`C13H21NO3`; `\"C13H21NO3 [M+H]+\"` is read too)
  --spectrum F   the MS2 peaks, one `mz intensity` pair per line (- = standard input), at most 5000
  --adduct A     the adduct of the precursor (default [M+H]+); fragments carry its charge
  --tol N        tolerance (default: 5 ppm with --res hr, 300 mDa with --res lr)
  --unit U       ppm (default) or mda, the unit of --tol
  --res R        hr (default) or lr: the tolerance when --tol is not given
  --max N        candidates per peak, 1 to 20 (5)
  --elements L   limits on the fragments, `C:1-20,N:0-2,Cl:0` (a fragment never has more atoms than the precursor)
  --dbe A,B      DBE window of the fragment ions (-0.5,100)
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
err_ppm, err_mda, dbe, ee, loss}]}]}. A peak that no sub-formula inside the limits explains is `unassigned` and has no formula. Exit codes: 2 a bad option,
number or request; 4 a file that cannot be read; 6 --out.";

fn read(path: &str) -> Result<String, Outcome> {
    let r = if path == "-" {
        std::io::read_to_string(crate::argv::stdin())
    } else {
        std::fs::read_to_string(path)
    };
    r.map_err(|e| Outcome::fail_error(&crate::error_text::file_error(path, e)))
}

/// `mz intensity` per line; a comma, semicolon, colon or tab also separates the two.
fn peaks(text: &str) -> Result<Vec<(f64, f64)>, Outcome> {
    let bad = |l: &str| Outcome::fail(&format!("not an `mz intensity` pair: {l}"));
    let mut out = Vec::new();
    for l in text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let mut it = l
            .split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | ':'))
            .filter(|t| !t.is_empty());
        match (
            it.next().and_then(|t| t.parse().ok()),
            it.next().and_then(|t| t.parse().ok()),
        ) {
            (Some(a), Some(b)) => out.push((a, b)),
            _ => return Err(bad(l)),
        }
    }
    Ok(out)
}

/// A number option: `name` needs a number.
fn number(name: &str, v: String) -> Result<f64, Outcome> {
    v.parse::<f64>()
        .ok()
        .ok_or_else(|| Outcome::fail(&format!("{name} needs a number")))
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
            "hr" | "lr" => r.lr = v == "lr",
            _ => return Err(Outcome::fail("--res is hr or lr")),
        },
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
            Request::from_json(&read(&p)?).map_err(|e| Outcome::fail_error(&e))?,
            out,
        ));
    }
    r.formula = pos.ok_or_else(|| {
        Outcome::fail("ms2 annotate needs a formula and --spectrum (or --request)")
    })?;
    r.peaks =
        peaks(&read(&spec.ok_or_else(|| {
            Outcome::fail("ms2 annotate needs --spectrum")
        })?)?)?;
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
mod tests {
    use crate::execute;

    fn run(a: &[&str]) -> crate::Outcome {
        execute(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn the_command_prints_the_engine_document_and_exits_are_pinned() {
        let d = std::env::temp_dir().join(format!("ms2annot-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let spec = d.join("s.txt");
        std::fs::write(
            &spec,
            "# invented peaks\n166.0863 100\n120.0808\t900\n91.5,5\n",
        )
        .unwrap();
        let s = spec.to_str().unwrap();
        let o = run(&[
            "ms2",
            "annotate",
            "C9H11NO2",
            "--spectrum",
            s,
            "--ref",
            "index=1",
            "--sn",
            "0.2",
        ]);
        assert_eq!(o.code, 0);
        let want = mzlab_core::composition::annot_route::route(
            r#"{"formula":"C9H11NO2","peaks":[[166.0863,100],[120.0808,900],[91.5,5]],"ref":{"index":1},"sn":0.2}"#,
        )
        .unwrap();
        assert_eq!(String::from_utf8(o.stdout).unwrap(), format!("{want}\n"));
        assert_eq!(run(&["ms2", "annotate", "--help"]).code, 0);
        for bad in [
            vec!["ms2", "annotate"],
            vec!["ms2", "annotate", "C9H11NO2"],
            vec!["ms2", "annotate", "C9H11NO2", "--spectrum", s, "--nope"],
            vec!["ms2", "annotate", "C9H11NO2", "--spectrum", s, "--ee", "x"],
            vec![
                "ms2",
                "annotate",
                "C9H11NO2",
                "--spectrum",
                s,
                "--ref",
                "index=9",
            ],
            vec!["ms2", "annotate", "Xx9", "--spectrum", s],
        ] {
            assert_eq!(run(&bad).code, 2, "{bad:?}");
        }
        assert_eq!(
            run(&[
                "ms2",
                "annotate",
                "C9H11NO2",
                "--spectrum",
                "/nonexistent/s.txt"
            ])
            .code,
            4
        );
        std::fs::remove_dir_all(&d).ok();
    }
}
