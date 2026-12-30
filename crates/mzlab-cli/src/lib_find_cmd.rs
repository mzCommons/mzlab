//! `mzlab-cli lib find`: a name, formula, InChIKey or precursor m/z looked up in several spectral libraries (`lib-find/1`).
//! The same function (`mzlab_lib::find`) as the Library window of the site and the app, so the bytes agree.

use std::path::Path;

use mzlab_core::error::Error;
use mzlab_lib::find::find_text;

// `lib edit`, here because the list of modules in lib.rs is at its size limit
#[path = "lib_edit_cmd.rs"]
pub(crate) mod edit;
#[path = "lib_import_cmd.rs"]
pub(crate) mod import;

use crate::extract;
use crate::Outcome;

pub const HELP: &str = "mzlab-cli lib find: look a name, formula, InChIKey or precursor m/z up in spectral libraries, as JSON (lib-find/1: `by`, `libraries` with
`entries` and `matches`, `hits` with `library`, `accession`, `name`, `formula`, `inchikey`, `adduct`, `precursor_mz`, `license`, and `duplicates`: the same compound
(InChIKey skeleton, adduct, polarity) in more than one library). Nothing is looked up online.

usage: mzlab-cli lib find VALUE FILE... [--by auto|name|formula|inchikey|mz] [--exact] [--ppm N] [--limit N] [--out PATH]

  VALUE        what to look for. With --by auto (the default) a number is an m/z, 14 capitals (or a full InChIKey) an InChIKey, capitals with digits a formula, else a name
  FILE...   .mzlib, .msp, .mgf, .mzspec or other library files, in the order the answer lists them
  --exact      a name must be the whole name (otherwise it only has to contain the text, ignoring case)
  --ppm N      window of the m/z search (default 10)
  --limit N      at most N hits per library (default 50)
exit codes: 0 answered (an empty `hits` is still an answer), 2 usage, 4 a library is missing or not readable, 6 --out not writable";

const VALUES: &[&str] = &["--by", "--ppm", "--limit", "--out"];
const FLAGS: &[&str] = &["--exact"];

pub fn run(args: Vec<String>) -> Outcome {
    let p = match extract::parse(args, VALUES, FLAGS) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    if p.pos.len() < 2 {
        return Outcome::fail("lib find needs a VALUE and at least one FILE");
    }
    let nums = match (p.num("--ppm"), p.num("--limit")) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(e), _) | (_, Err(e)) => return Outcome::fail(&e),
    };
    let (value, paths) = (&p.pos[0], &p.pos[1..]);
    if let Some(f) = paths.iter().find(|f| !Path::new(f).is_file()) {
        return Outcome::fail_error(&Error::new("err.cli.file").with("path", f.as_str()));
    }
    let mut files = Vec::new();
    for f in paths {
        match std::fs::read(f) {
            Ok(b) => files.push((f.clone(), b)),
            Err(_) => {
                return Outcome::fail_error(&Error::new("err.cli.file").with("path", f.as_str()))
            }
        }
    }
    let named: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(n, b)| (n.as_str(), b.as_slice()))
        .collect();
    let mut params = vec![
        (
            "value".to_string(),
            mzlab_core::json::Value::Str(value.clone()),
        ),
        (
            "by".to_string(),
            mzlab_core::json::Value::Str(p.get("--by").unwrap_or("auto").to_string()),
        ),
        (
            "exact".to_string(),
            mzlab_core::json::Value::Bool(p.flag("--exact")),
        ),
    ];
    for (k, v) in [("ppm", nums.0), ("top_n", nums.1)] {
        if let Some(v) = v {
            params.push((k.to_string(), mzlab_core::json::Value::Num(v)));
        }
    }
    for (n, b) in &named {
        if !n.ends_with(".mzlib")
            && let Ok(fmt) = mzlab_lib::parse::detect(n, b)
        {
            for w in mzlab_lib::parse::parse_warnings(fmt, b) {
                crate::stderr::put(format_args!("warning: {n}: {w}\n"));
            }
        }
    }
    match find_text(&params, &named) {
        Err(e) => crate::sample_select::fail(&e),
        Ok(doc) => crate::emit(doc + "\n", &p.out()),
    }
}

#[cfg(test)]
#[path = "lib_find_cmd_tests.rs"]
mod tests;
