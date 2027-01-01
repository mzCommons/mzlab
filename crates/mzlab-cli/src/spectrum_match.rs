//! `spectrum match`: one MS2 spectrum against spectral libraries, as `libmatch/1` (compounds with their spectra, scores and the peak pairs a mirror plot draws). The CLI
//! only selects the scan and the libraries; the search is `mzlab_lib::libmatch_req`, the function the site `.wasm` and the app's `libmatch` op call.
#![cfg_attr(target_family = "wasm", allow(dead_code, unused_imports))] // `run` is a stub there: the libraries are read from files

use std::path::PathBuf;

use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, Out, Value};

use super::export_cmd::{narrowing_of, scan_at, spectrum_of};
use super::At;
use crate::extract::{self, Parsed};
use crate::plain::alkanes_cmd;
use crate::Outcome;

#[path = "spectrum_match_tol.rs"]
mod tol;

pub const HELP: &str = "mzlab-cli spectrum match: one MS2 spectrum against spectral libraries, grouped by compound (libmatch/1).

usage: mzlab-cli spectrum match FILE (--rt MIN | --rt A,B [--precursor MZ] | --scan NO) --lib PATH... [--ms-level N] [--sample ID] [--polarity +|-] [--mode exact|analog] [--contaminants FILE] [--blank FILE] [--alkanes PATH] [--set NAME=VALUE...] [--out PATH]
       mzlab-cli spectrum match --spectrum SPECTRUM.json --lib PATH... [--set NAME=VALUE...] [--out PATH]

  --rt MIN      the scan nearest to MIN (minutes) at --ms-level (default 2); --scan NO: the scan with that number;
                --rt A,B [--precursor MZ]: the mean of the scans of one precursor from A to B
  --spectrum    a spectrum document instead of a file: {mz, it, prec, polarity} (as `spectrum export --spectrum`), or the one `spectrum get` writes
                (e.g. after `--minus-rt`, to search a spectrum without its background)
  --lib PATH    a .mzlib file, or a folder of them (their .mzlib files by name); repeat the option; at most 16 libraries. Each library is named by its file name
  --set N=V     tol (precursor window), tol_unit (ppm or da), frag_da. From FILE the defaults follow its resolution, as on the site (the note on stderr says them):
                high 5 ppm and 10 ppm of the highest peak (at least 0.005 Da), unit 0.5 Da and 0.5 Da. With --spectrum: 10 ppm and 0.01 Da.
                frag_ppm (a ppm window for the fragments, replaces frag_da), top (compounds kept, default 15), analogs (true: add the analogue search, default false),
                min_shared (default 1) requires a shared peak and a best score of at least 0.1 for exact matches.
                Use --set min_shared=0 to include all exact hits within the precursor window, subject to top,
                adduct (the ion of the spectrum is this adduct, e.g. [M+Na]+: it is searched as the polarity's [M+H]+ / [M-H]- of the same compound),
                mask (libraries searched, bit k = the k-th --lib file, default all),
                chrom (the chromatography of the file, as the libraries name theirs: a library that states the same one gets `drt`, the retention time of the
                scan minus the library's; no comma in the name; without it or without a scan time `rt_hint` is `query_unstated` and `drt` is null)
                ei (true: a spectrum with no precursor, electron ionization: it is matched by its fragments against the library entries that have none, with the Stein
                composite cosine; frag_da defaults to 0.5, the spectrum document needs no prec), ri (the retention index of the spectrum: it multiplies the score by 1 for
                an entry with the same index, down to 0.5 for one far from it, 0.75 for one with none), ri_sigma (RI units, default 100: the width of that factor;
                about 10 for a library measured on your own column, 0 = the index does not change the score), ri_window (drop entries whose retention index differs by more than this, 0 = off)
  --alkanes PATH  GC-EI: the retention index of the scan from an n-alkane series (a ri-ladder/1 file of peak alkanes, or the alkane run itself),
                with ei=true; --set ri=N wins. Outside the series the search runs without an index, and stderr says so
  --set ms1_mz=M  selected MS1 ion inside a DIA window. Without one, search the entire window by similarity only.
  isotopes      a high-resolution scan whose isolation window holds an isotope peak of its precursor (M+1): the isotope peaks of its fragments are joined before the comparison;
                `isotopes` says so and `measured` of each spectrum has the scores without it. A spectrum document needs acquisition, window_lo, window_hi (and charge)
  --mode M      exact (default): the identity window; analog: only spectra of a shifted precursor, ranked by the modified cosine, each with `delta_formula`
  --contaminants FILE  the site's `static/contaminanti/chiavi.json` (contaminants/1): a compound in it carries `contaminant` {classes, level}; nothing is hidden or reordered.
                `--set contaminant_entropy_min=N` (default 0.75) and `contaminant_peaks_min=N` (default 3) set the cut of `level`; analog and EI searches give no level
  --set ccs=N   row CCS in square angstroms. Report ccs_delta_pct for library names with [CCS=N], without changing scores.
  --set polymers=true  flag a polymer series in the query: peaks spaced by PEG (44.0262), PPG, PTMEG or PDMS; adds `polymer` {name,unit,delta,steps,mz}; `polymer_steps=N` (default 2) is the shortest chain
  --set compare=KEY1+KEY2[+KEY3]  the `inchikey14` of 2 or 3 compounds of the answer: adds `compare` with, per compound, the query peaks only it matches (`only`) and its strong library peaks the query lacks (`absent_mz`, `absent_it`); information only; a key not in the answer is refused
  --set flags=true  warning flags under the best compound (`flags`: `checked` and `items`, information only): `lead` (ahead of the next structure by under 0.05),
                and from FILE at high resolution `in_source` (a heavier co-eluting ion one neutral loss above the precursor) and `adduct` (another adduct of the same
                neutral mass co-elutes), read from the survey scan nearest the MS2 scan; `--blank FILE` adds `blank` (the precursor is in the blank scan at the same time)
  --spectrum documents may carry `ms1` and `blank` as {mz, it} for the same checks.
  --blank FILE  with `flags=true`: the blank file read at the scan time (`--sample` does not apply to it; one sample or an mzML)
  --out PATH    write there instead of the standard output

The document is the same one the information bar's Libraries tab draws on the site and in the app. `confidence` is always null: the identification level is the
Flow's `annot.level` step. Exit codes: 0 done, 2 usage, 4 file or library missing or unreadable, 5 unknown scan or sample, 6 --out not writable.";

const NAMES: [&str; 23] = [
    "ms1_mz",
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
    "ccs",
    "ei",
    "ri",
    "ri_sigma",
    "ri_window",
    "contaminant_entropy_min",
    "contaminant_peaks_min",
    "polymers",
    "polymer_steps",
    "compare",
    "flags",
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
    acquisition_fields(&mut o, &v);
    o.raw(",\"mz\":")
        .floats(&nums("mz")?)
        .raw(",\"it\":")
        .floats(&nums("it")?);
    // a reader with no scan time (mzXML) gives 0.0: that means «not stated», not a scan at time zero
    if let Some(rt) = v.get("rt").and_then(Value::f64).filter(|t| *t > 0.0) {
        o.raw(",\"rt\":").num(rt);
    }
    // the survey scan and the blank of a spectrum document (`flags=true`); those read from files come in `set` and win
    for k in ["ms1", "blank"] {
        let Some(d) = v.get(k).filter(|_| !set.iter().any(|(n, _)| n == k)) else {
            continue;
        };
        let list = |m: &str| -> Result<Vec<f64>> {
            d.get(m)
                .map_or(&[][..], Value::arr)
                .iter()
                .map(|x| {
                    x.f64()
                        .ok_or_else(|| Error::new("err.spectrum.match.set").with("name", k))
                })
                .collect()
        };
        o.raw(",")
            .str(k)
            .raw(":{\"mz\":")
            .floats(&list("mz")?)
            .raw(",\"it\":")
            .floats(&list("it")?)
            .raw("}");
    }
    for (k, x) in set {
        o.raw(",").str(k).raw(":");
        match (k.as_str(), x.as_str()) {
            ("tol_unit" | "chrom" | "mode" | "adduct" | "compare", _) => o.str(x),
            ("contaminants" | "ms1" | "blank" | "alkanes", _) => o.raw(x),
            ("analogs" | "ei" | "polymers" | "flags", "true" | "false") => o.raw(x),
            ("analogs" | "ei" | "polymers" | "flags", _) => {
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

/// `{"mz":[...],"it":[...]}` of the survey scan (MS level 1) nearest to `rt` minutes, of the polarity `pol` of the MS2 scan, from a file of one sample.
fn survey(file: &std::path::Path, sample: Option<u32>, rt: f64, pol: Option<i8>) -> Result<String> {
    extract::with_tmp("spectrum-match-ms1", |tmp| {
        let mut s = extract::open_sample(file, sample, tmp)?;
        s.routes.pol = pol;
        let doc = parse(spectrum_of(&mut s, &At::Nearest(rt), 1)?.as_bytes())?;
        let nums = |k: &str| -> Vec<f64> {
            doc.get(k)
                .map_or(&[][..], Value::arr)
                .iter()
                .filter_map(Value::f64)
                .collect()
        };
        let mut o = Out::default();
        o.raw("{\"mz\":")
            .floats(&nums("mz"))
            .raw(",\"it\":")
            .floats(&nums("it"));
        Ok(o.raw("}").0.clone())
    })
}

/// The `ms1` and `blank` members of the request when `flags=true`: the survey scan of FILE and of the blank at the time of the MS2 scan. A scan that cannot be read
/// is said on stderr and its check is not run (the engine lists only the checks it ran in `flags.checked`).
fn survey_members(
    set: &[(String, String)],
    spectrum: &str,
    from: Option<(&std::path::Path, Option<u32>)>,
    blank: Option<&str>,
) -> (Vec<(String, String)>, String) {
    let (mut items, mut warn) = (Vec::new(), String::new());
    if !set.iter().any(|(k, x)| k == "flags" && x == "true") {
        return (items, warn);
    }
    let doc = parse(spectrum.as_bytes()).ok();
    let member = |k: &str| doc.as_ref().and_then(|v| v.get(k).and_then(Value::f64));
    let rt = member("rt").filter(|t| *t > 0.0);
    let pol = member("polarity")
        .map(|p| p as i8)
        .filter(|p| *p == 1 || *p == -1);
    let Some(rt) = rt else {
        return (
            items,
            "warning: flags: the scan has no time, so no survey scan was read\n".into(),
        );
    };
    if let Some((file, sample)) = from {
        match survey(file, sample, rt, pol) {
            Ok(t) => items.push(("ms1".to_string(), t)),
            Err(e) => warn.push_str(&format!("warning: flags: no survey scan near {rt} min ({}), in-source and adduct checks not run\n", e.key)),
        }
    }
    if let Some(b) = blank {
        match survey(&PathBuf::from(b), None, rt, pol) {
            Ok(t) => items.push(("blank".to_string(), t)),
            Err(e) => warn.push_str(&format!(
                "warning: flags: blank {b} not read ({}), blank check not run\n",
                e.key
            )),
        }
    }
    (items, warn)
}

/// `set` with the `ms1` and `blank` members added when `flags=true`, and the warnings about a scan that could not be read.
fn with_survey(
    mut set: Vec<(String, String)>,
    spectrum: &Result<String>,
    from: Option<&(PathBuf, Option<u32>)>,
    blank: Option<&str>,
) -> (Vec<(String, String)>, String) {
    let Ok(sp) = spectrum else {
        return (set, String::new());
    };
    let (items, warn) = survey_members(&set, sp, from.map(|(f, s)| (f.as_path(), *s)), blank);
    set.extend(items);
    (set, warn)
}

/// The stderr line: how many compounds were found in how many libraries.
fn note(doc: &str) -> String {
    let Ok(v) = parse(doc.as_bytes()) else {
        return String::new();
    };
    let n = v.get("compounds").map_or(0, |c| c.arr().len());
    let libs = v.get("libraries").map_or(0, |c| c.arr().len());
    let mut out = format!("note: {n} compounds in {libs} libraries\n");
    // the peaks left after the cleaning of the query (those near the precursor are taken off)
    let none = |q: &Value| q.get("mz").is_some_and(|m| m.arr().is_empty());
    if v.get("query").is_some_and(none) {
        out = "note: the spectrum has no peak to compare, so no library was searched\n".into();
    }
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
const VALUED: [&str; 14] = [
    "--rt",
    "--precursor",
    "--polarity",
    "--scan",
    "--ms-level",
    "--sample",
    "--spectrum",
    "--lib",
    "--set",
    "--contaminants",
    "--blank",
    "--mode",
    "--alkanes",
    "--out",
];

#[cfg(not(target_family = "wasm"))]
pub fn run(args: Vec<String>) -> Outcome {
    let go = || -> std::result::Result<_, String> {
        let Some(p) = extract::parse(args, &VALUED, &[])? else {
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
    let (mut from, mut res) = (None, None);
    let spectrum = match (p.get("--spectrum"), p.pos.as_slice()) {
        (Some(f), []) => match std::fs::read_to_string(f).map(super::window::peak_doc) {
            Ok(Ok(t)) => Ok(t),
            Ok(Err(o)) => return o,
            Err(e) => Err(Error::new("err.export.read").with("path", format!("{f}: {e}"))),
        },
        (None, [file]) => {
            let at = match scan_at(&p) {
                Ok(a) => a,
                Err(o) => return o,
            };
            let only = match narrowing_of(&p, &at) {
                Ok(v) => v,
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
            from = Some((file.clone(), sample));
            tol::read(&file, sample, only, &at, level, &mut res)
        }
        _ => return Outcome::fail("give one FILE with --rt or --scan, or --spectrum FILE"),
    };
    let (set, mut warn) = with_survey(set, &spectrum, from.as_ref(), p.get("--blank"));
    let set = tol::of_file(set, res, &spectrum, &mut warn);
    match search(&libs, spectrum, set, p.get("--alkanes")) {
        Err(e) => crate::sample_select::fail(&e),
        Ok((t, series)) => {
            let (n, mut o) = (note(&t), crate::emit(t, &p.out()));
            if o.code == 0 {
                o.stderr = format!("{warn}{series}{n}");
            }
            o
        }
    }
}

/// The search of `run`: the series of `--alkanes` first (its errors keep their exit codes), then the engine. Returns the document and what
/// stderr says of the series.
#[cfg(not(target_family = "wasm"))]
fn search(
    libs: &[PathBuf],
    spectrum: Result<String>,
    set: Vec<(String, String)>,
    alkanes: Option<&str>,
) -> Result<(String, String)> {
    let (set, series) = alkanes_cmd::with_alkanes(set, alkanes)?;
    let req = request(&spectrum?, &set)?;
    let t = mzlab_lib::libmatch_req::match_files(libs, &req).map_err(mzlab_lib::error::to_core)?;
    let said = series + &alkanes_cmd::index_note(&t);
    Ok((t, said))
}

fn acquisition_fields(o: &mut Out, v: &Value) {
    // Do not infer a link from the nearest survey or copy IDs from the evidence.
    if v.get("coisolation").is_some() {
        for key in ["source_id", "scan_id", "coisolation"] {
            if let Some(value) = v.get(key) {
                o.raw(",").str(key).raw(":");
                mzlab_core::json::write_value(o, value);
            }
        }
    }
    if let Some(kind) = v.get("acquisition").and_then(Value::str) {
        o.raw(",\"acquisition\":")
            .str(kind)
            .raw(",\"window_lo\":")
            .opt(v.get("window_lo").and_then(Value::f64))
            .raw(",\"window_hi\":")
            .opt(v.get("window_hi").and_then(Value::f64));
    }
    if let Some(z) = v.get("charge").and_then(Value::f64) {
        o.raw(",\"charge\":").num(z);
    }
}

#[test]
fn dia_window_search_is_not_a_selected_ion() {
    use super::compare_tests::mzml;
    use super::match_tests::{library, IT, MZ};
    use crate::extract::tests::run;
    let peaks = MZ.iter().zip(IT).map(|(m, i)| (*m, i as f32)).collect();
    let (d, _) = mzml("window", "d.mzML", &[(1.0, 200.0, 25.0, peaks)]);
    library(&d, "alpha.mzlib", "Alpha", "AAAAAAAAAAAAAA-AAAAAAAAAA-N");
    let doc = d.join("dia.json");
    let search = |lo: f64, hi: f64, set: &str| {
        std::fs::write(&doc, format!(r#"{{"mz":{MZ:?},"it":{IT:?},"prec":204,"polarity":1,"acquisition":"DIA","window_lo":{lo},"window_hi":{hi}}}"#)).unwrap();
        run(&[
            "spectrum",
            "match",
            "--json",
            "--spectrum",
            &doc.to_string_lossy(),
            "--lib",
            &d.join("alpha.mzlib").to_string_lossy(),
            "--set",
            set,
        ])
    };
    for (lo, hi) in [(199., 209.), (198., 207.)] {
        let o = search(lo, hi, "tol=1");
        assert_eq!(o.code, 0, "{}", o.stderr);
        let v = parse(&o.stdout).unwrap();
        assert_eq!(v.get("compounds").unwrap().arr().len(), 1);
        let iso = v.get("isolation").unwrap();
        assert_eq!(
            iso.get("source").and_then(Value::str),
            Some("window_center")
        );
        assert_eq!(
            iso.get("search_mz").and_then(Value::f64),
            Some((lo + hi) / 2.)
        );
    }
    let ion = search(199., 209., "ms1_mz=204");
    assert!(String::from_utf8_lossy(&ion.stdout).contains("ms1_peak"));
    assert!(parse(&ion.stdout)
        .unwrap()
        .get("compounds")
        .unwrap()
        .arr()
        .is_empty());
    assert_ne!(search(199., 209., "ms1_mz=215").code, 0);
}

#[test]
fn match_request_keeps_declared_precursor_charge() {
    let doc = r#"{"mz":[50,60],"it":[1,2],"prec":300,"polarity":-1,"charge":2}"#;
    let req = request(doc, &[]).unwrap();
    let v = parse(req.as_bytes()).unwrap();
    assert_eq!(v.get("charge").and_then(Value::f64), Some(2.0));
}
