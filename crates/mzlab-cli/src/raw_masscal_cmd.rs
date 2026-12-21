//! `mzlab-cli raw masscal FILE` (`massacc/1`): the mass error of the lab background ions in one high-resolution file, the lock mass check of the TIC menu
//! «Check calibration». The same `mzlab_feat::massacc::check` and `contaminanti.json` as the app (`rpc_masscal.rs`) and the site (`rust-masscal.js`), with the
//! parameters the page sends as defaults, so the bytes are theirs (`crates/mzlab-desktop/tests/parity_masscal.rs`, `tests/test_masscal_wasm.py`).

use std::path::{Path, PathBuf};

use mzlab_core::error::Result;
use mzlab_core::json::Value;
use mzlab_core::jsonb::{num, text};
use mzlab_feat::massacc::{self, Params};

use crate::extract;
use crate::Outcome;

/// The lab list of background ions (one file for the page, the app and the CLI).
const CONTAMINANTS: &[u8] = include_bytes!("../../../mzlab/web/contaminanti.json");

/// What the page asks (`rust-bridge-info.js`, `/api/masscal`) when the user changes nothing.
const PAGE: [(&str, f64); 3] = [
    ("search_ppm", 20.0),
    ("min_intensity", 1e4),
    ("min_refs", 3.0),
];
const MODEL: &str = "linear_mz_rt";
const NAMES: [&str; 7] = [
    "search_ppm",
    "min_intensity",
    "min_refs",
    "robust",
    "model",
    "warn_offset_ppm",
    "warn_spread_ppm",
];

pub const HELP: &str = "mzlab-cli raw masscal: the lock mass (background ion) check of one high-resolution file, as JSON (massacc/1): each ion of the lab list
(contaminanti.json) found in the MS1 scans with its theoretical and observed m/z, error in ppm, scans, intensity and RT, and the offset and spread of the file.
The bytes the site and the app give for \"Check calibration\" on the TIC menu. Numbers only, no verdict.

usage: mzlab-cli raw masscal FILE [--set NAME=VALUE,...] [--sample ID] [--out PATH]

  FILE        an mzML, or any file the app reads, with high-resolution MS1 scans
  --set       search_ppm=20, min_intensity=10000, min_refs=3, model=linear_mz_rt (the page's values), robust=huber|ransac|none, warn_offset_ppm, warn_spread_ppm;
              every value used is in `params`
  --sample ID one sample of a file with several (.wiff); default the first
  --out PATH  write there instead of the standard output
for many files, a feature table to correct or your own reference ions: the Flow step qc.mass_accuracy (`mzlab-cli flow run`);
exit 0 answered, 1 the file could not be read, 2 usage, 4 the file is missing, 5 unknown sample, 6 --out not writable";

/// The parameters of the page, then each `--set NAME=VALUE` in order; a name the check does not read is a usage error.
fn params_of(sets: &[&str]) -> std::result::Result<Value, String> {
    let mut v: Vec<(String, Value)> = PAGE.iter().map(|(k, x)| (k.to_string(), num(*x))).collect();
    v.push(("model".into(), text(MODEL)));
    for s in sets.iter().flat_map(|s| s.split(',')) {
        let Some((k, x)) = s.split_once('=') else {
            return Err(format!("--set takes NAME=VALUE, not {s}"));
        };
        let k = k.trim();
        if !NAMES.contains(&k) {
            return Err(format!(
                "unknown --set name {k}; raw masscal takes {}",
                NAMES.join(", ")
            ));
        }
        let x = x.trim();
        let x = x.parse::<f64>().map_or_else(|_| text(x), num);
        match v.iter_mut().find(|(n, _)| n == k) {
            Some(e) => e.1 = x,
            None => v.push((k.into(), x)),
        }
    }
    Ok(Value::Obj(v))
}

fn one(f: &Path, sample: Option<u32>, p: &Params) -> Result<(String, String)> {
    extract::with_tmp("masscal", |tmp| {
        let mut s = extract::open_sample(f, sample, tmp)?;
        // the method record gives the lock mass the report names; a method that cannot be read leaves it null, as in the site and the app
        let method = s
            .mzml
            .method(&s.name, mzlab_core::method_fit::DOC_MAX as u64)
            .ok()
            .flatten()
            .unwrap_or_default();
        let idx = tmp.join("0.mzidx");
        let mut open = |_: usize| crate::open(&idx);
        let out = massacc::check::<std::fs::File, std::fs::File>(
            &mut open,
            &[(s.name.clone(), String::new())],
            &[method.as_str()],
            None,
            CONTAMINANTS,
            None,
            None,
            p,
        )?;
        Ok((out.json, s.note))
    })
}

pub fn run(args: Vec<String>) -> Outcome {
    let p = match extract::parse(args, &["--set", "--sample", "--out"], &[]) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let [file] = p.pos.as_slice() else {
        return Outcome::fail("raw masscal takes one file: mzlab-cli raw masscal --help");
    };
    let f = PathBuf::from(file);
    let params = match params_of(&p.all("--set")).map(|v| Params::from_value(&v)) {
        Ok(Ok(x)) => x,
        Ok(Err(e)) => return Outcome::fail(&crate::error_text::human_error(&e)),
        Err(m) => return Outcome::fail(&m),
    };
    if let Some(e) = crate::raw_cmd::missing(std::slice::from_ref(&f)) {
        return crate::sample_select::fail(&e);
    }
    let sample = match p.sample(&f) {
        Ok(s) => s,
        Err(m) => return Outcome::fail(&m),
    };
    match one(&f, sample, &params) {
        Ok((json, note)) => {
            let mut o = crate::emit(json, &p.out());
            if !note.is_empty() && o.code == 0 {
                o.stderr = format!("{}{note}\n", o.stderr);
            }
            o
        }
        Err(e) => crate::sample_select::fail(&e),
    }
}

#[cfg(test)]
#[path = "raw_masscal_cmd_tests.rs"]
mod tests;
