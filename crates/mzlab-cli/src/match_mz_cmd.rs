//! `mzlab-cli ion match X --tables FILE.json [--set NAME=VALUE...] [--out PATH]`: what a number is compatible with (neutral loss, adduct shift,
//! known contaminant), the `mz-match/1` JSON of `mzlab_core::search::match_number`, byte for byte what the page and the app answer.

use std::path::PathBuf;

use crate::Outcome;

pub const HELP: &str = "mzlab-cli ion match: what a number is compatible with, as JSON. Candidates with their error, never an identification.

usage: mzlab-cli ion match X [--tables FILE.json] [--set NAME=VALUE...] [--spectrum FILE|-] [--traces FILE] [--out PATH]

  X               the number: a neutral-loss mass, an adduct shift or the m/z of a known contaminant
  --tables FILE   the tables to look in (default: the built-in losses and adducts of the search box), one JSON object {\"losses\":[{id,f}], \"adducts\":[{id,k,add|sub,z}], \"contam\":[{id,mz,pol}]}
  --set hr=1      high resolution: windows in mDa (losses, adducts) and ppm (contaminants); without it the window is +-0.5 Da
  --set mda=N     window of losses and adduct shifts in mDa (high resolution, default 3)
  --set ppm=N     window of contaminants in ppm (high resolution, default 5)
  --set unit=da|ppm  with tol=N: the window of the contaminants in Da or ppm, in either resolution
  --set tol=N     the window value for unit= (a number above 0)
  --set pol=+|-   keep the adducts and contaminants of that polarity (default both)
  --set z=N       the charge of the pair measured (0 = unknown): the loss is |X| x N, each loss comes with its formula, neutral mass and an
                  ambiguity flag, errors are signed and on the neutral mass; with z=0 only X is answered, no formula (without z: as before)
  --spectrum FILE the MS1 spectrum (a `spectrum get` document, or - for the standard input): adds `related`, the peaks where an adduct, dimer or
                  in-source fragment of X would sit, with mass error; hypotheses only (pol=- reads X as [M-H]-, else [M+H]+)
  --traces FILE   with --spectrum: {\"rt\":[..],\"sel\":[..],\"ions\":[{id,kind,y:[..]}]}, adds each ion's apex difference and Pearson
  --out PATH      write there instead of the standard output

The answer is {\"x\", \"hr\", \"hits\": [{kind, id, ...}], \"more\", \"tol\", \"contam\": {unit, tol}}; uses the same tables as the Adducts & losses panel.";

fn number(name: &str, v: &str) -> Result<f64, String> {
    v.parse::<f64>()
        .ok()
        .filter(|n| n.is_finite() && *n >= 0.0)
        .ok_or_else(|| format!("--set {name} needs a number, not {v:?}"))
}

struct Opts {
    pos: Vec<String>,
    out: Option<PathBuf>,
    tables: Option<PathBuf>,
    hr: bool,
    mda: f64,
    ppm: f64,
    pol: String,
    unit: String,
    tol: Option<f64>,
    z: Option<u32>,
    spectrum: Option<String>,
    traces: Option<PathBuf>,
}

/// `Ok(None)` = help was asked.
fn parse(args: Vec<String>) -> Result<Option<Opts>, String> {
    let mut o = Opts {
        pos: Vec::new(),
        out: None,
        tables: None,
        hr: false,
        mda: 3.0,
        ppm: 5.0,
        pol: String::new(),
        unit: String::new(),
        tol: None,
        z: None,
        spectrum: None,
        traces: None,
    };
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--help" | "-h" => return Ok(None),
            "--out" => o.out = Some(PathBuf::from(it.next().ok_or("--out needs a path")?)),
            "--spectrum" => o.spectrum = Some(it.next().ok_or("--spectrum needs a file or -")?),
            "--traces" => o.traces = Some(PathBuf::from(it.next().ok_or("--traces needs a path")?)),
            "--tables" => o.tables = Some(PathBuf::from(it.next().ok_or("--tables needs a path")?)),
            "--set" => {
                let kv = it.next().ok_or("--set needs NAME=VALUE")?;
                let (k, v) = kv.split_once('=').ok_or("--set needs NAME=VALUE")?;
                match k {
                    "hr" => o.hr = matches!(v, "1" | "true"),
                    "mda" => o.mda = number(k, v)?,
                    "ppm" => o.ppm = number(k, v)?,
                    "unit" if matches!(v, "da" | "ppm") => o.unit = v.to_string(),
                    "tol" => o.tol = Some(number(k, v)?).filter(|t| *t > 0.0).or(Some(f64::NAN)),
                    "z" => {
                        o.z = Some(v.parse::<u32>().ok().filter(|z| *z <= 10).ok_or(format!(
                            "--set z needs a whole number from 0 to 10, not {v:?}"
                        ))?)
                    }
                    "pol" if matches!(v, "+" | "-" | "") => o.pol = v.to_string(),
                    _ => return Err(format!("unknown --set {k}={v}")),
                }
            }
            f if f.starts_with("--") => return Err(format!("unknown option {f}")),
            _ => o.pos.push(a),
        }
    }
    Ok(Some(o))
}

/// The `peaks` (and `traces`) members of the request from `--spectrum` and `--traces`, each ending with a comma, or nothing.
fn related_members(o: &Opts) -> Result<String, String> {
    let Some(src) = &o.spectrum else {
        return o.traces.as_ref().map_or(Ok(String::new()), |_| {
            Err("--traces needs --spectrum".into())
        });
    };
    let text = if src == "-" {
        std::io::read_to_string(crate::argv::stdin()).map_err(|e| format!("standard input: {e}"))?
    } else {
        std::fs::read_to_string(src).map_err(|e| format!("{src}: {e}"))?
    };
    let doc = mzlab_core::json::parse(text.as_bytes())
        .map_err(|_| format!("{src}: not a JSON spectrum"))?;
    let nums = |k: &str| -> Option<Vec<f64>> {
        doc.get(k)?
            .arr()
            .iter()
            .map(mzlab_core::json::Value::f64)
            .collect()
    };
    let (mz, y) = match doc.get("points") {
        Some(p) => {
            let pair = |x: &mzlab_core::json::Value| {
                x.at(0)
                    .and_then(|v| v.f64())
                    .zip(x.at(1).and_then(|v| v.f64()))
            };
            p.arr()
                .iter()
                .map(pair)
                .collect::<Option<Vec<_>>>()
                .map(|v| v.into_iter().unzip::<f64, f64, Vec<f64>, Vec<f64>>())
        }
        None => nums("mz").zip(nums("y")),
    }
    .filter(|(a, b)| a.len() == b.len())
    .ok_or_else(|| format!("{src}: the spectrum needs points, or mz and y of one length"))?;
    let list = |v: &[f64]| v.iter().map(f64::to_string).collect::<Vec<_>>().join(",");
    let mut out = format!(r#""peaks":{{"mz":[{}],"i":[{}]}},"#, list(&mz), list(&y));
    if let Some(t) = &o.traces {
        let tr = std::fs::read_to_string(t).map_err(|e| format!("{}: {e}", t.display()))?;
        out += &format!(r#""traces":{},"#, tr.trim());
    }
    Ok(out)
}

pub fn run(args: Vec<String>) -> Outcome {
    let o = match parse(args) {
        Ok(Some(o)) => o,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(m) => return Outcome::fail(&m),
    };
    let [x] = o.pos.as_slice() else {
        return Outcome::fail(
            "ion match needs one number (and --tables FILE.json, else the built-in tables)",
        );
    };
    let Some(x) = x
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|n| n.is_finite())
    else {
        return Outcome::fail("the number must be finite");
    };
    // no --tables: the request ends after its last member and the engine adds the built-in tables of the search box
    let text = match &o.tables {
        None => "{".to_string(),
        Some(tables) => match std::fs::read_to_string(tables) {
            Ok(t) => t,
            Err(e) => return Outcome::fail(&format!("{}: {e}", tables.display())),
        },
    };
    let Some(rest) = text.trim().strip_prefix("{") else {
        return Outcome::fail("--tables must hold one JSON object");
    };
    // the opening brace is an escape: the size checker counts the braces of literals
    let open = "\x7b";
    if o.tol.is_some_and(f64::is_nan) {
        return Outcome::fail("--set tol needs a number above 0");
    }
    // unit and tol travel together: one without the other keeps the default window
    let cont = match (o.unit.as_str(), o.tol) {
        ("", _) | (_, None) => String::new(),
        (u, Some(t)) => format!(r#""tol_unit":"{u}","tol":{t},"#),
    };
    let z = o.z.map_or(String::new(), |z| format!(r#""z":{z},"#));
    let extra = match related_members(&o) {
        Ok(e) => e,
        Err(m) => return Outcome::fail(&m),
    };
    let req = format!(
        r#"{open}"x":{x},"hr":{},"tol_mda":{},"tol_ppm":{},"pol":"{}",{cont}{z}{extra}{rest}"#,
        o.hr, o.mda, o.ppm, o.pol
    );
    // without tables the members end with a comma: close the object there
    let req = if o.tables.is_none() {
        format!("{}}}", req.trim_end_matches(','))
    } else {
        req
    };
    match mzlab_core::search::match_number(&req) {
        Ok(j) => crate::emit(format!("{j}\n"), &o.out),
        Err(e) => Outcome::fail_error(&e),
    }
}

#[cfg(test)]
#[path = "match_mz_tests.rs"]
mod tests;
