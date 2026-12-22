//! `mzlab-cli ion fit SPEC.json|- [--set NAME=VALUE,...]`: the isotope pattern of a formula against one measured spectrum, stick by stick
//! (`iso-fit/1`, `mzlab_core::isofit::fit_text`), byte for byte what the page (the library `.wasm`) and the app (`isofit` op) answer. The command
//! only builds the request: the points of the spectrum file (or of a data file, read by `spectrum get` itself), the request members that file
//! carries, and the ones given with `--set`.

use mzlab_core::isofit_json::PARAMS;
use mzlab_core::json::{parse, Out, Value};

use crate::Outcome;

pub const HELP: &str = "mzlab-cli ion fit: the isotope pattern of a formula against a measured spectrum, stick by stick, as JSON (iso-fit/1).

usage: mzlab-cli ion fit SPEC.json|-|FILE [--set NAME=VALUE,...]

  SPEC.json   the points of ONE spectrum: the answer of `mzlab-cli spectrum get FILE --rt A,B` (spectrum/1, \"points\": [[mz, y], ...])
              or {\"mz\": [...], \"y\": [...]}; - reads the standard input. The file may carry the members below too (a whole request);
              --set wins over the file. A file with \"spectra\": [{\"label\", \"points\"}, ...] is a batch (below)
  FILE        a data file (mzML, raw, wiff, ...): the spectrum is read as `spectrum get FILE` reads it, the same bytes as the two steps;
              --set rt=T (nearest scan) or rt=A-B (a window), or scan=N; several with ; (rt=6.2;7.4) make a batch;
              ms_level=N and sample=ID as in `spectrum get`
  --set       comma separated or repeated:
              formula=C10H12Cl2N2O (the neutral formula) and adduct=[M+H]+ (a name of the catalog, or [M+zH]z+ / [M-zH]z-
              for any charge z): both needed, here or in the file
              mode=unit (default): the sticks of `ion pattern`, one per nominal mass, tolerance in Da (triple quadrupole);
              mode=hr: the fine structure merged at the width of the instrument, tolerance in ppm
              kind=auto (default) reads from the spacing of the points whether they are a profile or centroids and says so (\"kind\");
              kind=profile, kind=centroid: the caller's word
              scale=fit (default): the observed intensities are scaled by least squares over the sticks found; scale=mono: on M alone
              min_rel=1 (lowest stick compared and lowest unexplained peak listed, % of the highest stick)
              unit: tol_da=0.5 (divided by the charge), margin=1.5 (Da each side of the sticks, the window to zoom on), sigma_da=0.2
              hr:   tol_ppm=5, margin=0.5, sigma_ppm=3, and ONE width: r200=0 (resolving power at m/z 200; 0 = the whole fine structure),
                    width_da or width_ppm (full width at half height)
              sigma_int=0.1 (expected relative intensity error of the score)
              saturation=N: a peak at or above N counts is saturated: its stick says \"saturated\":true and is left out of the
              scale and of the intensity score (warning warn.iso.fit.saturated)
              format=json (default) | csv (the table) | xlsx (the same table as an Excel workbook, bytes on stdout) | svg (the figure);
              label=TEXT names the spectrum in the table and the figure
              formula=F;G (several formulas) or several spectra: a batch, iso-fit-batch/1 (or its table as csv or xlsx), one row per
              spectrum and formula with score, sticks found and the m/z difference of M

  mzlab-cli spectrum get run.mzML --rt 6.2,6.4 | mzlab-cli ion fit - --set 'formula=C10H12Cl2N2O,adduct=[M+H]+'
  mzlab-cli ion fit run.mzML --set 'formula=C10H12Cl2N2O,adduct=[M+H]+,rt=6.2-6.4,format=svg' > fit.svg

The answer: \"sticks\": per theoretical stick {off, mz_theo, rel_theo, found, mz_obs, int_obs, rel_obs, d_mz_da, d_mz_ppm, d_rel (points),
d_rel_pct}; \"unexplained\": observed peaks of the cluster no stick takes; \"scale\" {factor, how}; \"window\" {mz0, mz1, y_top}; \"score\" {value 0-1,
mass, intensity, found, sticks, unexplained}; \"params\": every parameter with its value and source (given or default); \"warnings\".
The pattern is never moved onto the peaks: a shifted mass scale shows as d_mz_da. Evidence, not a verdict; the warnings also go to stderr.
Exit 1 an ion that cannot be (the adduct removes more atoms than there are, an element without isotope data); 2 a bad formula, adduct name
or parameter; 4 an unreadable spectrum. A spectrum with no peak of the pattern is an answer (exit 0) with its warnings.";

/// The text members of a request (`format=csv` prints the table instead of `iso-fit/1`, `label` names the spectrum in it).
const TEXTS: [&str; 7] = [
    "formula", "adduct", "mode", "kind", "scale", "format", "label",
];

/// Members of `--set` that only the one-step form reads: where to take the spectrum in a data file (`spectrum get` options).
const AT: [&str; 4] = ["rt", "scan", "ms_level", "sample"];

/// The `spectrum/1` documents of a data file, one per `rt` (`A` or `A-B`) or `scan` given (`;` between several), read by `spectrum get`
/// itself, so the one-step form gives the bytes of `spectrum get FILE ... | ion fit -`. Each comes with its name in a batch.
fn from_file(file: &str, at: &[(String, String)]) -> Result<Vec<(String, String)>, Outcome> {
    let get = |k: &str| at.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
    let (flag, list) = match (get("rt"), get("scan")) {
        (Some(r), None) => ("--rt", r),
        (None, Some(n)) => ("--scan", n),
        _ => return Err(Outcome::fail("ion fit on a data file needs --set rt=T (or rt=A-B, several with ;) or scan=N, not both")),
    };
    let mut out = Vec::new();
    for item in list.split(';').map(str::trim).filter(|x| !x.is_empty()) {
        let mut a = vec![
            "spectrum".to_string(),
            "get".into(),
            file.to_string(),
            flag.into(),
            item.replacen('-', ",", 1),
        ];
        for (k, f) in [("ms_level", "--ms-level"), ("sample", "--sample")] {
            if let Some(v) = get(k) {
                a.extend([f.to_string(), v]);
            }
        }
        let o = crate::execute(&a);
        if o.code != 0 {
            return Err(o);
        }
        let name = if flag == "--rt" {
            ["rt ", item].concat()
        } else {
            ["scan ", item].concat()
        };
        out.push((name, String::from_utf8_lossy(&o.stdout).into_owned()));
    }
    if out.is_empty() {
        return Err(Outcome::fail("ion fit: --set rt= or scan= is empty"));
    }
    Ok(out)
}

/// `"mz":[..],"y":[..]` of a spectrum document (`points`, or `mz` and `y`), or `None` when it holds neither.
fn points(doc: &Value) -> Option<String> {
    let nums = |k: &str| -> Option<Vec<f64>> { doc.get(k)?.arr().iter().map(Value::f64).collect() };
    let (mz, y): (Vec<f64>, Vec<f64>) = match doc.get("points") {
        Some(p) => {
            let pair = |x: &Value| {
                x.at(0)
                    .and_then(Value::f64)
                    .zip(x.at(1).and_then(Value::f64))
            };
            p.arr()
                .iter()
                .map(pair)
                .collect::<Option<Vec<_>>>()?
                .into_iter()
                .unzip()
        }
        None => (nums("mz")?, nums("y")?),
    };
    let mut o = Out::default();
    o.raw("\"mz\":").floats(&mz).raw(",\"y\":").floats(&y);
    (mz.len() == y.len()).then_some(o.0)
}

/// The stderr lines: what was found, and each warning as the catalogue says it.
fn notes(doc: &str) -> String {
    let Ok(v) = parse(doc.as_bytes()) else {
        return String::new();
    };
    let at = |a: &str, b: &str| v.get(a).and_then(|x| x.get(b));
    let num = |a: &str, b: &str| at(a, b).and_then(Value::f64).unwrap_or(0.0);
    let mut s = format!(
        "note: {} of {} sticks found, {} unexplained, score {} (scale: {}, {} points)\n",
        num("score", "found"),
        num("score", "sticks"),
        num("score", "unexplained"),
        num("score", "value"),
        at("scale", "how").and_then(Value::str).unwrap_or(""),
        at("kind", "value").and_then(Value::str).unwrap_or("")
    );
    for w in v.get("warnings").map_or(&[][..], Value::arr) {
        let key = w.get("key").and_then(Value::str).unwrap_or("");
        let text = |x: &Value| x.f64().map_or(String::new(), |n| n.to_string());
        let par = w.entries().iter().filter(|(k, _)| k != "key");
        let par = par.map(|(k, x)| (k.clone(), text(x))).collect();
        s += &format!("warning: {}\n", crate::error_text::notice_text(key, par));
    }
    s
}

/// The points member(s) of the request and the spectrum document they came from (whose other request members are read too): one spectrum, the
/// `spectra` of a file, or one spectrum per time of a data file (a batch).
fn spectrum_part(src: &str, at: &[(String, String)]) -> Result<(String, Option<Value>), Outcome> {
    let data = src != "-" && !src.to_ascii_lowercase().ends_with(".json");
    let docs = if data {
        from_file(src, at)?
    } else {
        match crate::emit::text_in(src) {
            Ok(t) => vec![(String::new(), t)],
            Err(e) => return Err(Outcome::fail(&e)),
        }
    };
    let bad = || {
        Outcome::fail_error(&mzlab_core::Error::new("err.iso.fit.input").with("what", "spectrum"))
    };
    let doc = parse(docs[0].1.as_bytes()).ok();
    // one spectrum: its points; several (rt=A;B) or a file with `spectra`: the list of a batch
    let pts = if docs.len() > 1 {
        let mut o = Out::default();
        o.raw("\"spectra\":[");
        for (i, (name, t)) in docs.iter().enumerate() {
            let Some(p) = parse(t.as_bytes()).ok().as_ref().and_then(points) else {
                return Err(bad());
            };
            o.raw(if i > 0 { ",{\"label\":" } else { "{\"label\":" })
                .str(name)
                .raw(",")
                .raw(&p)
                .raw("}");
        }
        o.raw("]");
        o.0
    } else if let Some(sp) = doc.as_ref().and_then(|d| d.get("spectra")) {
        let mut o = Out::default();
        o.raw("\"spectra\":");
        mzlab_core::json::write_value(&mut o, sp);
        o.0
    } else {
        match doc.as_ref().and_then(points) {
            Some(p) => p,
            None => return Err(bad()),
        }
    };
    Ok((pts, doc))
}

/// One `--set` value: request members (name and JSON value) into `set`, the place of the spectrum in a data file into `at`.
fn set_items(
    v: &str,
    set: &mut Vec<(String, String)>,
    at: &mut Vec<(String, String)>,
) -> Result<(), Outcome> {
    for item in v.split(',').filter(|i| !i.is_empty()) {
        let mut o = Out::default();
        match item.split_once('=') {
            Some((k, x)) if AT.contains(&k) => at.push((k.to_string(), x.to_string())),
            Some((k, x)) if TEXTS.contains(&k) => {
                o.str(x);
                set.push((k.to_string(), o.0));
            }
            Some((k, x)) if PARAMS.contains(&k) && x.parse::<f64>().is_ok() => {
                o.num(x.parse().unwrap_or(0.0));
                set.push((k.to_string(), o.0));
            }
            _ => {
                let names = [&TEXTS[..], &PARAMS[..], &AT[..]].concat().join(", ");
                let e = mzlab_core::Error::new("err.iso.fit.set")
                    .with("item", item)
                    .with("names", names);
                return Err(Outcome::fail_error(&e));
            }
        }
    }
    Ok(())
}

pub fn run(args: Vec<String>) -> Outcome {
    let mut pos = Vec::new();
    // the request members given with --set: name and JSON value
    let mut set: Vec<(String, String)> = Vec::new();
    // where to read the spectrum of a data file (rt, scan, ms_level, sample)
    let mut at: Vec<(String, String)> = Vec::new();
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--help" | "-h" => return Outcome::ok(format!("{HELP}\n").into_bytes()),
            "--set" => {
                let Some(v) = it.next() else {
                    return Outcome::fail("--set needs NAME=VALUE");
                };
                if let Err(o) = set_items(&v, &mut set, &mut at) {
                    return o;
                }
            }
            o if o.starts_with("--") => return Outcome::fail(&format!("unknown option {o}")),
            _ => pos.push(a),
        }
    }
    let [src] = pos.as_slice() else {
        return Outcome::fail("ion fit needs one spectrum file (or - for the standard input)");
    };
    let (pts, doc) = match spectrum_part(src, &at) {
        Ok(x) => x,
        Err(o) => return o,
    };
    // the request members the file carries, unless --set gives them
    let from_file = doc.iter().flat_map(|d| d.entries()).filter(|(k, _)| {
        (TEXTS.contains(&k.as_str()) || PARAMS.contains(&k.as_str()))
            && !set.iter().any(|(n, _)| n == k)
    });
    let mut req = Out::default();
    req.raw("{").raw(&pts);
    for (k, v) in from_file {
        req.raw(",").str(k).raw(":");
        mzlab_core::json::write_value(&mut req, v);
    }
    for (k, v) in &set {
        req.raw(",").str(k).raw(":").raw(v);
    }
    req.raw("}");
    match mzlab_core::isofit_json::fit_bytes(&req.0) {
        // the JSON answers end with a line feed; one comparison repeats its facts and warnings on stderr
        Ok(b) if b.first() == Some(&b'{') => {
            let j = String::from_utf8_lossy(&b).into_owned();
            let mut o = Outcome::ok(format!("{j}\n").into_bytes());
            if j.starts_with("{\"schema\":\"iso-fit/1\"") {
                o.stderr += &notes(&j);
            }
            o
        }
        // the CSV table and the SVG end their own lines, the workbook is bytes
        Ok(b) => Outcome::ok(b),
        Err(e) => Outcome::fail_error(&e),
    }
}

#[cfg(test)]
#[path = "ion_fit_cmd_tests.rs"]
pub(crate) mod tests;
