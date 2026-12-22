//! `mzlab-cli ms2 checks MZ --ms1 FILE|- [options]`: how pure the isolation of an MS2 precursor was and how well the MS1 isotope pattern fits each candidate
//! formula. The `querychecks/1` document of `mzlab_feat::interp::querychk_route`, byte for byte what the page and the app answer.

use std::path::PathBuf;

use mzlab_feat::interp::querychk_route::{run_request, Request};

use crate::Outcome;

pub const HELP: &str = "mzlab-cli ms2 checks: purity of the precursor isolation and isotope score of each candidate formula, as JSON (evidence, never an identification).

usage: mzlab-cli ms2 checks (MZ --ms1 FILE|- | --request REQUEST.json) [--json] [--out PATH]

  MZ             m/z of the precursor of the library entry
  --ms1 F        the MS1 peaks of the scan next to the MS2, one `mz intensity` pair per line (- = standard input), at most 20000
  (the flag form gives the purity of a +-0.5 window; `window`, `formulas`, `charge`, `hr` and `tag` are set in a --request file)
  --request F    a whole request object (the JSON `mzlab/web/rust-querychk.js` sends; the other options are then not read)
  --json         the only format (accepted so that the command reads like the others)
  --out PATH     write there instead of the standard output

The answer is `querychecks/1`: {tag, precursor, hr, purity (0 to 1 or null), chimeric, isotopes: [{formula, score (0 to 1 or null), error}]}.
Exit codes: 2 a bad option, number or request; 4 a file that cannot be read; 6 --out.";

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
            _ => return Err(Outcome::fail(&format!("not an `mz intensity` pair: {l}"))),
        }
    }
    Ok(out)
}

fn number(name: &str, v: &str) -> Result<f64, Outcome> {
    v.parse::<f64>()
        .ok()
        .ok_or_else(|| Outcome::fail(&format!("{name} needs a number")))
}

fn parse(args: Vec<String>) -> Result<(Request, Option<PathBuf>), Outcome> {
    let (mut out, mut pos, mut ms1, mut req) = (None, None, None, None);
    let mut r =
        Request::from_json(r#"{"precursor":1,"ms1":[]}"#).map_err(|e| Outcome::fail_error(&e))?;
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
            _ => return Err(Outcome::fail("ms2 checks takes one precursor m/z")),
        }
        let v = it
            .next()
            .ok_or_else(|| Outcome::fail(&format!("{a} needs a value")))?;
        match a.as_str() {
            "--out" => out = Some(PathBuf::from(v)),
            "--ms1" => ms1 = Some(v),
            "--request" => req = Some(v),
            _ => return Err(Outcome::fail(&format!("unknown option {a}"))),
        }
    }
    if let Some(p) = req {
        return Ok((
            Request::from_json(&read(&p)?).map_err(|e| Outcome::fail_error(&e))?,
            out,
        ));
    }
    let mz = pos.ok_or_else(|| {
        Outcome::fail("ms2 checks needs a precursor m/z and --ms1 (or --request)")
    })?;
    r.precursor = number("the precursor", &mz)?;
    r.ms1 = peaks(&read(
        &ms1.ok_or_else(|| Outcome::fail("ms2 checks needs --ms1"))?,
    )?)?;
    // the same limits the request reader applies, so a flag run and a request run cannot disagree
    let body = mzlab_feat::interp::querychk_route::to_json(&r);
    Ok((
        Request::from_json(&body).map_err(|e| Outcome::fail_error(&e))?,
        out,
    ))
}

pub fn run_cmd(args: Vec<String>) -> Outcome {
    match parse(args) {
        Ok((r, out)) => crate::emit(format!("{}\n", run_request(&r)), &out),
        Err(o) => o,
    }
}

#[cfg(test)]
#[path = "ms2_checks_cmd_tests.rs"]
mod tests;
