//! `mzlab-cli search TEXT [--table FILE] [--spectrum FILE] [--file NAME...] [--set NAME=VALUE...] [--out PATH]`: the answer of the
//! search box of the pages (`search/1`, `mzlab_core::search_box::route`), byte for byte what the page and the app give for the same request.
//! The contaminant lists and the compound catalogue are the built-in ones of the pages (compiled in).

use std::path::PathBuf;

use mzlab_core::json::{parse, Value};
use mzlab_core::jsonb::{num, text, write, Obj};

use crate::Outcome;

pub const HELP: &str = "mzlab-cli search: what a typed text is compatible with, as the search box of the pages answers it (JSON).

usage: mzlab-cli search TEXT [--table FILE] [--spectrum FILE] [--file NAME...] [--set NAME=VALUE...] [--out PATH]

  TEXT            a number (18, 63.0441), a formula (C6H12O6, C9H8O4-H, C9H8O4 [M-H]-), a jump (m/z 305.1, rt 4.2, 4.2 min), a feature ID
                  (feature 12, #12), a name of the built-in catalog or contaminant lists (3 letters or more, with scans=1 or --table) or a calculation:
                  two masses (400.1 400.1023, 305.1 - 261.1), a window (5 ppm 400), R 400 0.01, 10 ng/mL caffeine in nM, dilute 1 mg/mL to
                  10 ng/mL in 1 mL, CF2 series 412.9664, kmd CF2 412.9664
  --table FILE    a feature table, a JSON array of {id, mz, rt} (or {\"features\": [...]}): its features that fit are listed
  --spectrum FILE a spectrum, JSON {mz: [...], y: [...]} or that of `spectrum get`: a number is also looked for among its peaks
  --file NAME     an open file by name (repeat it; the first is file 0): a piece of a name, or scan 12 in NAME, finds it
  --set res=hr|lr   the resolution of the files; unset: a number with three decimals or more is high resolution, the rest is
  --set scans=1     files with scans are open: the XIC rows are offered (default 0)
  --set pol=+|-     the polarity of the files: the common ions of a formula (default +)
  --set rt=A,B      the RT range of the chromatogram (min): a number inside it is also offered as a cursor jump
  --set tol_mda=N   window of losses and adduct shifts at high resolution, mDa (default 3)
  --set tol_ppm=N   window of contaminants and table m/z at high resolution, ppm (default 5)
  --set tol_da=N    window of table m/z at unit resolution, Da (default 0.5)
  --set tol_rt=N    window of table RT, min (default 0.1)
  --out PATH      write there instead of the standard output

The answer is {schema \"search/1\", text, kind, hr, groups: [{id, title_key, rows: [{kind, label_key, values, detail_key, action: {verb, args}}]}],
ion, needs, params}: compatibilities with their error, never an identification. Exit 0 with an answer (groups may be empty), 2 for an empty TEXT.";

/// The compound catalogue of the pages: a name (`geosmin M+H`) and a conversion that names a compound (`10 ng/mL caffeine in nM`) are looked up there.
const CATALOGUE: &str = include_str!("../../../mzlab/web/molecules/catalogue.csv");

/// The two lists of the request from the built-in contaminant lists: the ions (`contam`) and the names (`names`).
fn lists() -> (Value, Value) {
    let doc = parse(crate::plain::mol_find_cmd::LISTS.as_bytes()).unwrap_or(Value::Null);
    let items: Vec<&Value> = doc
        .get("lists")
        .map(Value::arr)
        .unwrap_or_default()
        .iter()
        .flat_map(|l| l.get("items").map(Value::arr).unwrap_or_default())
        .collect();
    let s = |v: &Value, k: &str| text(v.get(k).and_then(Value::str).unwrap_or(""));
    let n = |v: &Value, k: &str| num(v.get(k).and_then(Value::f64).unwrap_or(0.0));
    let contam = items
        .iter()
        .filter(|i| i.get("mz").and_then(Value::f64).is_some())
        .map(|i| {
            Obj::new()
                .put("name", s(i, "name"))
                .put("adduct", s(i, "adduct"))
                .put("mz", n(i, "mz"))
                .put("pol", n(i, "pol"))
                .done()
        });
    let names = items.iter().map(|i| {
        Obj::new()
            .put("name", s(i, "name"))
            .put("formula", s(i, "formula"))
            .put("adduct", s(i, "adduct"))
            .done()
    });
    (Value::Arr(contam.collect()), Value::Arr(names.collect()))
}

fn positive(k: &str, v: &str) -> Result<f64, String> {
    v.parse::<f64>()
        .ok()
        .filter(|x| x.is_finite() && *x > 0.0)
        .ok_or_else(|| format!("--set {k} needs a number above 0, not {v:?}"))
}

/// The table of `--table`: an array of features, or an object holding one under `features`.
fn table(path: &str) -> Result<Value, String> {
    let t = crate::emit::text_in(path)?;
    let v = parse(t.as_bytes()).map_err(|_| format!("--table {path}: not JSON"))?;
    match v {
        Value::Arr(_) => Ok(v),
        Value::Obj(_) => v
            .get("features")
            .filter(|f| matches!(f, Value::Arr(_)))
            .cloned()
            .ok_or_else(|| format!("--table {path}: no features array")),
        _ => Err(format!("--table {path}: not a JSON array of features")),
    }
}

/// The spectrum of `--spectrum`: an object with the two arrays `mz` and `y`.
fn spectrum(path: &str) -> Result<Value, String> {
    let t = crate::emit::text_in(path)?;
    let v = parse(t.as_bytes()).map_err(|_| format!("--spectrum {path}: not JSON"))?;
    match (v.get("mz"), v.get("y")) {
        (Some(Value::Arr(_)), Some(Value::Arr(_))) => Ok(v),
        // the document of `spectrum get` holds pairs
        _ => {
            let p = crate::plain::peaks_in::of_doc(&v).ok_or_else(|| {
                format!("--spectrum {path}: needs {{\"mz\": [...], \"y\": [...]}} or `points`")
            })?;
            let (mz, y) = p.into_iter().map(|(m, y)| (num(m), num(y))).unzip();
            Ok(Obj::new()
                .put("mz", Value::Arr(mz))
                .put("y", Value::Arr(y))
                .done())
        }
    }
}

/// The request of the arguments, the built-in lists included; `Ok(None)` = help.
pub(crate) fn request(args: Vec<String>) -> Result<Option<(String, Option<PathBuf>)>, String> {
    let (mut pos, mut out, mut o, mut files) = (Vec::new(), None, Obj::new(), Vec::new());
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        let mut next = |what: &str| it.next().ok_or(format!("{a} needs {what}"));
        match a.as_str() {
            "--help" | "-h" => return Ok(None),
            "--json" => {}
            "--table" => o.set("table", table(&next("a path")?)?),
            "--spectrum" => o.set("spectrum", spectrum(&next("a path")?)?),
            "--file" => files.push(next("a name")?),
            "--out" => out = Some(PathBuf::from(next("a path")?)),
            "--set" => {
                let kv = next("NAME=VALUE")?;
                let (k, v) = kv.split_once('=').ok_or("--set needs NAME=VALUE")?;
                match (k, v) {
                    ("res", "hr" | "lr") => o.set("hr", Value::Bool(v == "hr")),
                    ("scans", "0" | "1") => o.set("scans", Value::Bool(v == "1")),
                    ("pol", "+" | "-") => o.set("pol", text(v)),
                    ("rt", _) => {
                        let r: Vec<f64> =
                            v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                        let [lo, hi] = r[..] else {
                            return Err(format!("--set rt needs A,B, not {v:?}"));
                        };
                        o.set("rt_range", Value::Arr(vec![num(lo), num(hi)]));
                    }
                    ("tol_mda" | "tol_ppm" | "tol_da" | "tol_rt", _) => {
                        o.set(k, num(positive(k, v)?))
                    }
                    _ => return Err(format!("unknown --set {k}={v}")),
                }
            }
            f if f.starts_with("--") => return Err(format!("unknown option {f}")),
            _ => pos.push(a),
        }
    }
    let t = pos.join(" ");
    if t.trim().is_empty() {
        return Err("search needs a TEXT".into());
    }
    if !files.is_empty() {
        let fs = files.iter().enumerate().map(|(k, n)| {
            Obj::new()
                .put("k", num(k as f64))
                .put("name", text(n))
                .done()
        });
        o.set("files", Value::Arr(fs.collect()));
    }
    let (contam, names) = lists();
    let req = Obj::new()
        .put("text", text(&t))
        .extend(o)
        .put("contam", contam)
        .put("names", names)
        .put("catalogue", text(CATALOGUE));
    Ok(Some((write(&req.done()), out)))
}

pub fn run(args: Vec<String>) -> Outcome {
    let (req, out) = match request(args) {
        Ok(Some(r)) => r,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(m) => return Outcome::fail(&m),
    };
    match mzlab_core::search_box::route(&req) {
        Ok(j) => crate::emit(format!("{j}\n"), &out),
        Err(e) => Outcome::fail_error(&e),
    }
}

#[cfg(test)]
#[path = "search_cmd_tests.rs"]
mod tests;
