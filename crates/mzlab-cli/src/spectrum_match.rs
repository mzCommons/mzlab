//! `spectrum match`: one MS2 spectrum against spectral libraries, as `libmatch/1` (compounds with their spectra, scores and the peak pairs a mirror plot draws). The CLI
//! only selects the scan and the libraries; the search is `mzlab_lib::libmatch_req`, the function the site `.wasm` and the app's `libmatch` op call.
#![cfg_attr(target_family = "wasm", allow(dead_code, unused_imports))] // `run` is a stub there: the libraries are read from files

use std::path::PathBuf;

use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, Out, Value};

use super::export_cmd::{scan_at, spectrum_of};
use crate::extract::{self, Parsed};
use crate::Outcome;

pub const HELP: &str = "mzlab-cli spectrum match: one MS2 spectrum against spectral libraries, grouped by compound (libmatch/1).

usage: mzlab-cli spectrum match FILE (--rt MIN | --scan NO) --lib PATH... [--ms-level N] [--sample ID] [--mode exact|analog] [--contaminants FILE] [--set NAME=VALUE...] [--out PATH]
       mzlab-cli spectrum match --spectrum SPECTRUM.json --lib PATH... [--set NAME=VALUE...] [--out PATH]

  --rt MIN      the scan nearest to MIN (minutes) at --ms-level (default 2); --scan NO: the scan with that number
  --spectrum    a spectrum document instead of a file: {mz, it, prec, polarity} (as `spectrum export --spectrum`)
  --lib PATH    a .mzlib file, or a folder of them (their .mzlib files by name); repeat the option; at most 16 libraries. Each library is named by its file name
  --set N=V     tol (precursor window, default 10), tol_unit (ppm or da, default ppm: use da with a unit-resolution file), frag_da (default 0.01),
                frag_ppm (a ppm window for the fragments, replaces frag_da), top (compounds kept, default 15), analogs (true: add the analogue search, default false),
                min_shared (0 or 1, default 1: a candidate with no shared peak, matching only the precursor mass, is left out; 0 keeps it),
                adduct (the ion of the spectrum is this adduct, e.g. [M+Na]+: it is searched as the polarity's [M+H]+ / [M-H]- of the same compound),
                mask (libraries searched, bit k = the k-th --lib file, default all),
                chrom (the chromatography of the file, as the libraries name theirs: a library that states the same one gets `drt`, the retention time of the
                scan minus the library's; no comma in the name; without it or without a scan time `rt_hint` is `query_unstated` and `drt` is null)
                ei (true: a spectrum with no precursor, electron ionisation: it is matched by its fragments against the library entries that have none, with the Stein
                composite cosine; frag_da defaults to 0.3, the spectrum document needs no prec), ri (the retention index of the spectrum, it multiplies the score by a
                Gaussian factor of the difference to the entry's, sigma 10), ri_window (drop entries whose retention index differs by more than this, 0 = off)
  --mode M      exact (default): the identity window; analog: only spectra of a shifted precursor, ranked by the modified cosine, each with `delta_formula`
  --contaminants FILE  the site's `static/contaminanti/chiavi.json` (contaminants/1): a compound in it carries `contaminant` {classes, level}; nothing is hidden or reordered.
                `--set contaminant_entropy_min=N` (default 0.75) and `contaminant_peaks_min=N` (default 3) set the cut of `level`; analog and EI searches give no level
  --set polymers=true  flag a polymer series in the query: peaks spaced by PEG (44.0262), PPG, PTMEG or PDMS; adds `polymer` {name,unit,delta,steps,mz}; `polymer_steps=N` (default 2) is the shortest chain
  --set compare=KEY1+KEY2[+KEY3]  the `inchikey14` of 2 or 3 compounds of the answer: adds `compare` with, per compound, the query peaks only it matches (`only`) and its strong library peaks the query lacks (`absent_mz`, `absent_it`); information only; a key not in the answer is refused
  --out PATH    write there instead of the standard output

The document is the same one the information bar's Libraries tab draws on the site and in the app. `confidence` is always null: the identification level is the
Flow's `annot.level` step. Exit codes: 0 done, 2 usage, 4 file or library missing or unreadable, 5 unknown scan or sample, 6 --out not writable.";

const NAMES: [&str; 19] = [
    "mode",
    "adduct",
    "tol",
    "tol_unit",
    "frag_da",
    "frag_ppm",
    "top",
    "analogs",
    "min_shared",
    "mask",
    "chrom",
    "ei",
    "ri",
    "ri_window",
    "contaminant_entropy_min",
    "contaminant_peaks_min",
    "polymers",
    "polymer_steps",
    "compare",
];

/// `--set NAME=VALUE` as the members of the request; the engine refuses a value it cannot read.
fn set_members(p: &Parsed) -> std::result::Result<Vec<(String, String)>, String> {
    let mut items: Vec<(String, String)> = Vec::new();
    if let Some(m) = p.get("--mode") {
        items.push(("mode".into(), m.into()));
    }
    for v in p.all("--set") {
        for item in v.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            let (k, x) = item
                .split_once('=')
                .ok_or(format!("--set needs NAME=VALUE: {item}"))?;
            if !NAMES.contains(&k) {
                return Err(format!("--set {k}: unknown name"));
            }
            items.retain(|(n, _)| n != k);
            items.push((k.to_string(), x.to_string()));
        }
    }
    if let Some(f) = p.get("--contaminants") {
        items.push(("contaminants".into(), contaminant_entries(f)?));
    }
    Ok(items)
}

/// The `entries` of a `contaminants/1` file as the request's JSON array; a file of another format is refused.
fn contaminant_entries(path: &str) -> std::result::Result<String, String> {
    let text = std::fs::read(path).map_err(|e| format!("--contaminants {path}: {e}"))?;
    let doc = parse(&text).map_err(|_| format!("--contaminants {path}: not JSON"))?;
    let entries = match (doc.get("format").and_then(Value::str), doc.get("entries")) {
        (Some("contaminants/1"), Some(e)) => e.arr(),
        _ => return Err(format!("--contaminants {path}: not a contaminants/1 file")),
    };
    let mut o = Out::default();
    o.raw("[");
    let mut written = 0;
    for e in entries {
        let (key, classes) = (e.arr().first().and_then(Value::str), e.arr().get(1));
        let Some(key) = key else { continue };
        o.raw(if written > 0 { ",[" } else { "[" })
            .str(key)
            .raw(",[");
        for (j, c) in classes
            .map_or(&[][..], Value::arr)
            .iter()
            .filter_map(Value::str)
            .enumerate()
        {
            if j > 0 {
                o.raw(",");
            }
            o.str(c);
        }
        o.raw("]]");
        written += 1;
    }
    Ok(o.raw("]").0.clone())
}

/// The request text of the engine from the spectrum document and the `--set` members.
pub(super) fn request(spectrum: &str, set: &[(String, String)]) -> Result<String> {
    let v = parse(spectrum.as_bytes())?;
    // every entry must be a number: dropping one alone would pair the peaks wrongly
    let nums = |k: &str| -> Result<Vec<f64>> {
        v.get(k)
            .map_or(&[][..], Value::arr)
            .iter()
            .map(|x| {
                x.f64()
                    .ok_or_else(|| Error::new("err.spectrum.match.set").with("name", k))
            })
            .collect()
    };
    let ei = set.iter().any(|(k, x)| k == "ei" && x == "true");
    let prec = match v.get("prec").and_then(Value::f64) {
        Some(p) => p,
        None if ei => 0.0,
        None => return Err(Error::new("err.spectrum.match.precursor")),
    };
    let pol = v.get("polarity").and_then(Value::f64).unwrap_or(0.0);
    let mut o = Out::default();
    o.raw("{\"prec\":")
        .num(prec)
        .raw(",\"pol\":")
        .num(if pol > 0.0 {
            1.0
        } else if pol < 0.0 {
            -1.0
        } else {
            0.0
        });
    o.raw(",\"mz\":")
        .floats(&nums("mz")?)
        .raw(",\"it\":")
        .floats(&nums("it")?);
    // a reader with no scan time (mzXML) gives 0.0: that means «not stated», not a scan at time zero
    if let Some(rt) = v.get("rt").and_then(Value::f64).filter(|t| *t > 0.0) {
        o.raw(",\"rt\":").num(rt);
    }
    for (k, x) in set {
        o.raw(",").str(k).raw(":");
        match (k.as_str(), x.as_str()) {
            ("tol_unit" | "chrom" | "mode" | "adduct" | "compare", _) => o.str(x),
            ("contaminants", _) => o.raw(x),
            ("analogs" | "ei" | "polymers", "true" | "false") => o.raw(x),
            ("analogs" | "ei" | "polymers", _) => {
                return Err(Error::new("err.spectrum.match.set").with("name", k))
            }
            _ => match x.parse::<f64>() {
                Ok(n) if n.is_finite() => o.num(n),
                _ => return Err(Error::new("err.spectrum.match.set").with("name", k)),
            },
        };
    }
    Ok(o.raw("}").0.clone())
}

/// The stderr line: how many compounds were found in how many libraries.
fn note(doc: &str) -> String {
    let Ok(v) = parse(doc.as_bytes()) else {
        return String::new();
    };
    let n = v.get("compounds").map_or(0, |c| c.arr().len());
    let libs = v.get("libraries").map_or(0, |c| c.arr().len());
    let mut out = format!("note: {n} compounds in {libs} libraries\n");
    // a damaged file is dropped and counted, never silent (exit code stays 0: the intact libraries answered)
    if let Some(sk) = v.get("skipped") {
        let bad = sk.get("libraries").map_or(0, |c| c.arr().len());
        let entries = sk.get("entries").and_then(|e| e.f64()).unwrap_or(0.0);
        if bad > 0 || entries > 0.0 {
            out.push_str(&format!(
                "warning: skipped {bad} damaged libraries and {entries} damaged entries\n"
            ));
        }
    }
    out
}

#[cfg(target_family = "wasm")]
pub fn run(_: Vec<String>) -> Outcome {
    Outcome::fail("spectrum match is not available in the wasm build")
}

#[cfg(not(target_family = "wasm"))]
pub fn run(args: Vec<String>) -> Outcome {
    let valued = [
        "--rt",
        "--scan",
        "--ms-level",
        "--sample",
        "--spectrum",
        "--lib",
        "--set",
        "--contaminants",
        "--mode",
        "--out",
    ];
    let go = || -> std::result::Result<_, String> {
        let Some(p) = extract::parse(args, &valued, &[])? else {
            return Ok(Err(HELP));
        };
        let libs: Vec<PathBuf> = p.all("--lib").iter().map(PathBuf::from).collect();
        if libs.is_empty() {
            return Err("spectrum match needs --lib PATH".into());
        }
        let set = set_members(&p)?;
        Ok(Ok((p, libs, set)))
    };
    let (p, libs, set) = match go() {
        Ok(Ok(x)) => x,
        Ok(Err(h)) => return Outcome::ok(format!("{h}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let spectrum = match (p.get("--spectrum"), p.pos.as_slice()) {
        (Some(f), []) => std::fs::read_to_string(f)
            .map_err(|e| Error::new("err.export.read").with("path", format!("{f}: {e}"))),
        (None, [file]) => {
            let at = match scan_at(&p) {
                Ok(a) => a,
                Err(o) => return o,
            };
            let level = match p.get("--ms-level") {
                None => 2,
                Some(_) => match p.level() {
                    Ok(l) => l,
                    Err(e) => return Outcome::fail(&e),
                },
            };
            let file = PathBuf::from(file);
            let sample = match p.sample_of("--sample", &file) {
                Ok(s) => s,
                Err(e) => return Outcome::fail(&e),
            };
            extract::with_tmp("spectrum-match", |tmp| {
                let mut s = extract::open_sample(&file, sample, tmp)?;
                spectrum_of(&mut s, &at, level)
            })
        }
        _ => return Outcome::fail("give one FILE with --rt or --scan, or --spectrum FILE"),
    };
    let doc = spectrum.and_then(|sp| request(&sp, &set)).and_then(|req| {
        mzlab_lib::libmatch_req::match_files(&libs, &req).map_err(mzlab_lib::error::to_core)
    });
    match doc {
        Err(e) => crate::sample_select::fail(&e),
        Ok(t) => {
            let n = note(&t);
            let mut o = crate::emit(t, &p.out());
            if o.code == 0 {
                o.stderr = n;
            }
            o
        }
    }
}
