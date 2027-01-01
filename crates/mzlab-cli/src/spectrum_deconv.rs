//! `spectrum get FILE (--scan N | --rt A[,B]) --deconvolve`: one high-resolution spectrum into isotope clusters with charge and neutral mass
//! (`spec-deconv/1`, `mzlab_core::specdeconv::deconvolve_text`), byte for byte what the page (library `.wasm`, `spec_deconv`) and the app (`specdeconv`
//! op) answer for the same lines. The command reads the spectrum as `spectrum get` does (the route's lines), names the resolution and polarity of the
//! file, and adds the `--set` members.

use std::path::PathBuf;

use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, Out, Value};

use super::{asked, query, At};
use crate::extract::{self, Parsed};
use crate::Outcome;

/// The `--set` members as JSON members: numbers as numbers, the rest as text (the engine says which name or value it refuses).
fn set_members(p: &Parsed) -> std::result::Result<String, String> {
    let mut o = Out::default();
    for v in p.all("--set") {
        for kv in v.split(',').filter(|x| !x.trim().is_empty()) {
            let (k, x) = kv
                .split_once('=')
                .ok_or(format!("--set needs NAME=VALUE: {kv}"))?;
            o.raw(",").str(k.trim()).raw(":");
            match x.trim().parse::<f64>() {
                Ok(n) if n.is_finite() => o.num(n),
                _ => o.str(x.trim()),
            };
        }
    }
    Ok(o.0)
}

/// The request for the lines of the spectrum: the points, the resolution and the polarity of the file's level, then `--set` (which wins).
fn request(text: &str, hr: bool, neg: bool, set: &str, csv: bool) -> Result<String> {
    let bad = || Error::new("error.badIndex");
    let v = parse(text.as_bytes())?;
    let nums = |k: &str| -> Option<Vec<f64>> { v.get(k)?.arr().iter().map(Value::f64).collect() };
    let (mz, y) = (nums("mz").ok_or_else(bad)?, nums("y").ok_or_else(bad)?);
    let mut o = Out::default();
    o.raw("{\"mz\":").floats(&mz).raw(",\"y\":").floats(&y);
    // a profile scan also carries its line: the answer then adds the resolving power of each peak
    if let (Some(pm), Some(py)) = (nums("pmz"), nums("py")) {
        o.raw(",\"pmz\":").floats(&pm).raw(",\"py\":").floats(&py);
    }
    o.raw(",\"mode\":").str(if hr { "hr" } else { "unit" });
    if !set.contains("\"polarity\"") {
        o.raw(",\"polarity\":").str(if neg { "neg" } else { "pos" });
    }
    if csv {
        o.raw(",\"format\":\"csv\"");
    }
    o.raw(set).raw("}");
    Ok(o.0)
}

/// The stderr line: how many clusters of which charges, how many peaks left.
fn notes(doc: &str) -> String {
    let Ok(v) = parse(doc.as_bytes()) else {
        return String::new();
    };
    let n = |k: &str| v.get(k).and_then(Value::f64).unwrap_or(0.0);
    let mut z: Vec<i64> = v.get("clusters").map_or(vec![], |c| {
        c.arr()
            .iter()
            .filter_map(|c| c.get("charge").and_then(Value::f64))
            .map(|x| x as i64)
            .collect()
    });
    z.sort_unstable();
    z.dedup();
    format!(
        "note: {} clusters (charges {:?}) from {} peaks, {} unassigned\n",
        n("n_clusters"),
        z,
        n("n_peaks"),
        n("unassigned")
    )
}

/// `spectrum get FILE (--rt A[,B] | --scan N) --deconvolve [--set NAME=VALUE,...] [--format csv]`: the spectrum as `spectrum get` reads it, then the engine.
pub(crate) fn run(p: &Parsed, file: PathBuf, at: At, level: Option<u8>) -> Outcome {
    let go = || -> std::result::Result<_, String> {
        for f in [
            "--minus",
            "--minus-sample",
            "--minus-rt",
            "--bin",
            "--peak",
            "--id",
            "--fill-ms",
            "--precursor",
            "--mz-offset",
        ] {
            if p.get(f).is_some() {
                return Err(format!(
                    "--deconvolve reads one spectrum as it is: not with {f}"
                ));
            }
        }
        if p.flag("--sum") {
            return Err("--deconvolve reads one spectrum as it is: not with --sum".into());
        }
        let pol = super::pol::option(p)?;
        Ok((p.sample(&file)?, p.csv()?, p.out(), set_members(p)?, pol))
    };
    let (sample, csv, out, set, polarity) = match go() {
        Ok(a) => a,
        Err(e) => return Outcome::fail(&e),
    };
    let r = extract::with_tmp("spectrum", |tmp| -> Result<(String, String)> {
        let mut s = extract::open_sample(&file, sample, tmp)?;
        s.routes.pol = polarity;
        let a = asked(&mut s, &at, level, None)?;
        let text = super::answer(&mut s, &query(&a.pairs), a.level)?;
        let scans = &s.routes.idx.scans;
        let hr = mzlab_core::iteminfo::hr_profile(scans, a.level == 1, true).on;
        // the polarity of the scans read (the level's scans in the window), not of the whole file
        let (w0, w1) = a.window;
        let of: Vec<_> = scans
            .iter()
            .filter(|x| x.level == a.level && x.rt >= w0 - 1e-9 && x.rt <= w1 + 1e-9)
            .filter(|x| super::pol::reads(&s, x.polarity))
            .collect();
        let neg = !of.is_empty() && of.iter().all(|x| x.polarity < 0);
        let doc = mzlab_core::specdeconv::deconvolve_text(&request(&text, hr, neg, &set, csv)?)?;
        let note = if csv { String::new() } else { notes(&doc) };
        Ok((doc, s.note.clone() + &note))
    });
    super::finish(r, &out)
}
