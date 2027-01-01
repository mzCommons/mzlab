//! The request of a library match as JSON text, and its answer (`libmatch/1`): the one function the site's worker, the app and `mzlab-cli spectrum match` call,
//! so the three give the same bytes. The libraries are already open (`LibSet`); the request holds the query spectrum and the tolerances.
//!
//! Request: `{"prec": 301.1, "pol": 1, "mz": [...], "it": [...], "tol": 10, "tol_unit": "ppm"|"da", "frag_da": 0.01, "frag_ppm": 0, "top": 15,
//! "analogs": false, "min_shared": 1, "mask": 3, "names": ["a", "b"], "rt": 5.2, "chrom": "C18 / water-MeOH / 18 min"}`. `rt` (minutes) and `chrom` give a retention hint (`drt`) only for the libraries that state the same chromatography. Only `prec`, `mz` and `it` are required; with `"ei": true` (electron ionisation) `prec` is not read and `ri`, `ri_sigma`, `ri_window` can be given (`matchres/ei.rs`) and `alkanes` (a `ri-ladder/1` object: without `ri` the index comes from `rt`, `query_ri` says it); the defaults are listed in the schema notes of `libraries.md`.
//! With `min_shared=1` (default), exact hits need a shared peak and a best score of at least 0.1. Set `min_shared=0` to remove both filters.

mod coisolation;

use crate::error::{Error, Result};
use crate::frag_tol::FragTol;
use crate::io::Source;
use crate::isofold::Isolation;
use crate::libset::LibSet;
use crate::matchres::{match_ei, match_query, EiParams, MatchParams, MatchResult};
use crate::search::{Query, Tol};
use mzlab_picchi::sortc::SortC;
use serde_json::Value;

fn bad(field: &'static str) -> Error {
    Error::new("err.lib.match.request").with("field", field)
}

fn nums(v: &Value, field: &'static str) -> Result<Vec<f64>> {
    v.get(field)
        .and_then(Value::as_array)
        .ok_or_else(|| bad(field))?
        .iter()
        .map(|x| {
            x.as_f64()
                .filter(|n| n.is_finite())
                .ok_or_else(|| bad(field))
        })
        .collect()
}

fn num(v: &Value, field: &'static str, default: f64) -> Result<f64> {
    match v.get(field) {
        None | Some(Value::Null) => Ok(default),
        Some(x) => x
            .as_f64()
            .filter(|n| n.is_finite())
            .ok_or_else(|| bad(field)),
    }
}

/// A tolerance of the request: a number that is not negative.
fn tolerance(v: &Value, field: &'static str, default: f64) -> Result<f64> {
    let t = num(v, field, default)?;
    if t < 0.0 {
        Err(bad(field))
    } else {
        Ok(t)
    }
}

/// The fragment window of an EI search. Most EI libraries hold integer masses, and a hydrogen-rich ion above m/z 270 weighs over 0.3 more than its integer.
const EI_FRAG_DA: f64 = 0.5;

/// The EI search settings of a request (`top`, `ri`, `ri_sigma`, `ri_window`, `names`).
fn ei_params(v: &Value, frag: FragTol, mask: u16, pol: i8) -> Result<EiParams> {
    Ok(EiParams {
        frag,
        mask,
        top_compounds: num(v, "top", 15.0)?.clamp(1.0, 100.0) as usize,
        ri: match v.get("ri") {
            None | Some(Value::Null) => None,
            Some(_) => Some(num(v, "ri", 0.0)?),
        },
        ri_sigma: tolerance(v, "ri_sigma", crate::stein::RI_SIGMA)?,
        ri_window: tolerance(v, "ri_window", 0.0)?,
        pol,
        lib_names: lib_names(v),
    })
}

/// The `names` of a request: the library names the result echoes back.
fn lib_names(v: &Value) -> Vec<String> {
    v.get("names")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .map(|n| n.as_str().unwrap_or("").to_string())
                .collect()
        })
        .unwrap_or_default()
}

/// `adduct` of the request: the spectrum's ion is this adduct, so it is searched as the polarity's default one (the engine's adduct table, `flow` build only).
/// Gives the precursor and the polarity to search: a request that states none has the one of its adduct.
fn read_as_adduct(v: &Value, prec: f64, pol: i8, ei: bool) -> Result<(f64, i8)> {
    match v.get("adduct").and_then(Value::as_str) {
        None => Ok((prec, pol)),
        Some(_) if ei => Err(bad("adduct")),
        #[cfg(feature = "flow")]
        Some(a) => {
            crate::matchres::adduct::as_default_adduct(prec, a, pol).ok_or_else(|| bad("adduct"))
        }
        #[cfg(not(feature = "flow"))]
        Some(_) => Err(bad("adduct")),
    }
}

/// Runs the request over the libraries of `set` and returns the `libmatch/1` document; a query with no usable peak gives an empty one.
pub fn match_text<S: Source>(set: &LibSet<S>, request: &str) -> Result<String> {
    let mut v: Value = serde_json::from_str(request).map_err(|_| bad("request"))?;
    let isolation = isolation_query(&mut v)?;
    let survey = coisolation::report(&v, isolation.as_ref());
    let query_ri = index_from_alkanes(&mut v)?;
    let mut doc = search_text(set, v)?;
    for (field, evidence) in [
        (",\"isolation\":", isolation),
        (",\"coisolation\":", survey),
        (",\"query_ri\":", query_ri),
    ] {
        if let Some(value) = evidence {
            doc.pop();
            doc.push_str(field);
            doc.push_str(&value.to_string());
            doc.push('}');
        }
    }
    Ok(doc)
}

/// An EI request with `alkanes` (a `ri-ladder/1` object) and no `ri` takes the index of its `rt` from that series; `query_ri` of the answer says it
/// (null outside the series or without a scan time: no index then).
fn index_from_alkanes(v: &mut Value) -> Result<Option<Value>> {
    if v["ei"] != Value::Bool(true) || !v["alkanes"].is_object() {
        return Ok(None);
    }
    let series = mzlab_core::ri::Ladder::parse(v["alkanes"].to_string().as_bytes())
        .map_err(|_| bad("alkanes"))?;
    if !v["ri"].is_null() {
        return Ok(None);
    }
    let index = v["rt"].as_f64().and_then(|t| series.shown_at(t));
    let value = index.map_or(Value::Null, Value::from);
    v["ri"] = value.clone();
    Ok(Some(value))
}

// A file target need not be the midpoint of an asymmetric isolation interval.
fn isolation_query(v: &mut Value) -> Result<Option<Value>> {
    let chosen = num(v, "ms1_mz", f64::NAN)?;
    let dia = v["acquisition"] == "DIA";
    if !dia && chosen.is_finite() {
        return Err(bad("ms1_mz"));
    }
    if !dia && v["acquisition"] != "DDA" {
        return Ok(None);
    }
    let (lo, hi) = (num(v, "window_lo", 0.0)?, num(v, "window_hi", 0.0)?);
    if lo <= 0.0 || hi <= lo {
        return Err(bad("window_lo"));
    }
    let source = if !dia {
        "file"
    } else if chosen.is_finite() {
        if !(lo..=hi).contains(&chosen) {
            return Err(bad("ms1_mz"));
        }
        v["prec"] = chosen.into();
        "ms1_peak"
    } else {
        // an ion or a shifted mass needs a precursor, the window gives none
        if v.get("adduct").is_some() {
            return Err(bad("adduct"));
        }
        if v["mode"] == "analog" {
            return Err(bad("mode"));
        }
        v["analogs"] = false.into();
        v["prec"] = (lo + (hi - lo) / 2.0).into();
        v["tol"] = ((hi - lo) / 2.0).into();
        v["tol_unit"] = "da".into();
        v["charge"] = Value::Null;
        v["window_only"] = true.into();
        "window_center"
    };
    Ok(Some(
        serde_json::json!({"acquisition":v["acquisition"],"lo":lo,"hi":hi,"source":source,"search_mz":v["prec"]}),
    ))
}

/// One request. `mode`: "exact" (the identity window, the default) or "analog" (only the shifted spectra, ranked by the modified cosine).
fn search_text<S: Source>(set: &LibSet<S>, v: Value) -> Result<String> {
    let ei = v.get("ei").and_then(Value::as_bool).unwrap_or(false);
    // electron ionisation has no precursor: the entries with none are searched by fragments and retention index
    let prec = if ei { 0.0 } else { num(&v, "prec", f64::NAN)? };
    if !ei && (prec.is_nan() || prec <= 0.0) {
        return Err(bad("prec"));
    }
    let (mz, it) = (nums(&v, "mz")?, nums(&v, "it")?);
    if mz.len() != it.len() {
        return Err(bad("it"));
    }
    let pol = match num(&v, "pol", 0.0)? {
        p if p > 0.0 => 1,
        p if p < 0.0 => -1,
        _ => 0,
    };
    let observed = prec;
    let (prec, pol) = read_as_adduct(&v, prec, pol, ei)?;
    // the precursor seen and, when it is read as another adduct, the one searched
    let ion = (observed, v.get("adduct").map(|_| prec));
    let tol = tolerance(&v, "tol", 10.0)?;
    let exact = match v.get("tol_unit").and_then(Value::as_str).unwrap_or("ppm") {
        "ppm" => Tol::Ppm(tol),
        "da" => Tol::Da(tol),
        _ => return Err(bad("tol_unit")),
    };
    let frag = FragTol::from_params(
        tolerance(&v, "frag_da", if ei { EI_FRAG_DA } else { 0.01 })?,
        tolerance(&v, "frag_ppm", 0.0)?,
    );
    let mask = match v.get("mask") {
        None | Some(Value::Null) => set.all(),
        Some(m) => {
            m.as_u64()
                .and_then(|m| u16::try_from(m).ok())
                .ok_or_else(|| bad("mask"))?
                & set.all()
        }
    };
    if ei {
        let p = ei_params(&v, frag, mask, pol)?;
        let Some(q) = Query::new(0.0, pol, &mz, &it) else {
            let mut m = MatchParams::new(exact, frag, mask);
            m.top_compounds = p.top_compounds;
            return Ok(MatchResult::empty(&m).to_json());
        };
        let mut r = match_ei(set, &q, &p)?;
        extras(&mut r, &v, false, frag, (ion, pol, exact))?;
        return Ok(r.to_json());
    }
    let mut p = MatchParams::new(exact, frag, mask);
    p.pol = pol;
    p.top_compounds = num(&v, "top", 15.0)?.clamp(1.0, 100.0) as usize;
    p.rt = match v.get("rt") {
        None | Some(Value::Null) => None,
        Some(_) => Some(num(&v, "rt", 0.0)?),
    };
    p.chrom = v.get("chrom").and_then(Value::as_str).unwrap_or("").into();
    // 0 or 1: a higher value would cut the shortlist after it is ranked, not choose the best spectra that qualify
    p.min_shared = num(&v, "min_shared", 1.0)?.clamp(0.0, 1.0) as usize;
    p.analogs = v.get("analogs").and_then(Value::as_bool).unwrap_or(false);
    match v.get("mode").and_then(Value::as_str) {
        None | Some("exact") => {}
        Some("analog") => {
            p.identity = false;
            p.analogs = true;
        }
        Some(_) => return Err(bad("mode")),
    }
    p.lib_names = lib_names(&v);
    let scan = scan_window(&v, observed)?;
    let Some(q) = Query::of_scan(prec, exact.window(prec), pol, (&mz, &it), (scan, frag)) else {
        return Ok(MatchResult::empty(&p).to_json());
    };
    let mut r = match_query(set, &q, &p)?;
    r.check_charge(num(&v, "charge", 0.0)?, pol);
    if v["window_only"] == true {
        r.no_delta();
    }
    extras(&mut r, &v, p.identity, frag, (ion, pol, exact))?;
    Ok(r.to_json())
}

/// The isolation window of the scan when the request states one and a precursor in it (`isolation_query` has checked its numbers).
fn scan_window(v: &Value, prec: f64) -> Result<Option<Isolation>> {
    if v["acquisition"].is_null() || v["window_only"] == true {
        return Ok(None);
    }
    let charge = num(v, "charge", 0.0)?.abs().min(100.0) as u32;
    Ok(Some(Isolation {
        prec,
        lo: num(v, "window_lo", 0.0)?,
        hi: num(v, "window_hi", 0.0)?,
        charge,
    }))
}

/// The flags the request asks for on top of the search: contaminants, a polymer series and the peaks that tell the `compare` compounds apart.
fn extras(
    r: &mut crate::matchres::MatchResult,
    v: &Value,
    identity: bool,
    frag: FragTol,
    ion: ((f64, Option<f64>), i8, Tol),
) -> Result<()> {
    if let Some(c) = crate::matchres::contam::parse(v) {
        crate::matchres::contam::tag(r, &c, identity);
    }
    if !v["ccs"].is_null() {
        let observed = num(v, "ccs", 0.0)?;
        if observed <= 0.0 {
            return Err(bad("ccs"));
        }
        for hit in r.compounds.iter_mut().flat_map(|c| &mut c.spectra) {
            hit.ccs_delta_pct = hit
                .reference_ccs
                .and_then(|n| crate::matchres::ccs_delta_pct(observed, n));
        }
    }
    polymer_tag(r, v);
    compare_tag(r, v, frag)?;
    flags_tag(r, v, ion)
}

/// The warning flags under the best compound when the request has `flags: true` (LIB-RED-FLAGS); `ion` is the precursor (seen, searched), its polarity and the window.
fn flags_tag(
    r: &mut crate::matchres::MatchResult,
    v: &Value,
    ion: ((f64, Option<f64>), i8, Tol),
) -> Result<()> {
    use crate::matchres::flags;
    match flags::parse(v) {
        None => Ok(()),
        Some(Ok(req)) => {
            flags::tag(r, &req, ion.0, ion.1, ion.2);
            Ok(())
        }
        Some(Err(name)) => Err(bad(name)),
    }
}

/// Names what tells apart the compounds of `compare` (LIB-ISOMER-COMPARE); a key that is not among the compounds, or not 2 or 3 keys, is refused.
fn compare_tag(r: &mut crate::matchres::MatchResult, v: &Value, frag: FragTol) -> Result<()> {
    use crate::matchres::compare;
    match compare::parse(v) {
        None => Ok(()),
        Some(Ok(keys)) if compare::tag(r, &keys, frag) => Ok(()),
        Some(_) => Err(bad("compare")),
    }
}

/// Flags the polymer series of the query when the request has `polymers`.
fn polymer_tag(r: &mut crate::matchres::MatchResult, v: &Value) {
    if let Some(n) = crate::matchres::polymer::parse(v) {
        crate::matchres::polymer::tag(r, n);
    }
}

/// The `.mzlib` files of a list of paths: a file is itself, a folder gives the `.mzlib` files in it by name. `match_files` refuses more than `libset::MAX_LIBS`.
#[cfg(not(target_arch = "wasm32"))]
pub fn library_files(paths: &[std::path::PathBuf]) -> Result<Vec<std::path::PathBuf>> {
    let mut out = Vec::new();
    for p in paths {
        if p.is_dir() {
            let io = || Error::new("lib.err.io").with("path", p.display());
            let mut inner = Vec::new();
            for e in std::fs::read_dir(p).map_err(|_| io())? {
                inner.push(e.map_err(|_| io())?.path());
            }
            inner.retain(|f| {
                f.extension()
                    .is_some_and(|x| x.eq_ignore_ascii_case("mzlib"))
            });
            inner.sortc_by(|a, b| a.cmp(b));
            out.extend(inner);
        } else {
            out.push(p.clone());
        }
    }
    Ok(out)
}

/// Opens the `.mzlib` files of `paths` (see `library_files`) and runs the request over them: what `mzlab-cli spectrum match` and the app's `libmatch` op call.
/// Without `names` in the request the libraries are named by their file stem.
#[cfg(not(target_arch = "wasm32"))]
pub fn match_files(paths: &[std::path::PathBuf], request: &str) -> Result<String> {
    use crate::io::ReadSeekSource;
    use crate::read::{Library, CACHE_BYTES};
    let files = library_files(paths)?;
    if files.is_empty() {
        return Err(bad("lib"));
    }
    crate::libset::at_most(files.len())?; // before a slim file is completed
                                          // a slim file (no Flash index: a package as downloaded, copied by hand) is completed in a copy of its own, removed when the search is done or fails;
                                          // declared before `libs`, so the libraries are closed before their files are removed
    let mut copies = Copies(Vec::new());
    let mut libs = Vec::with_capacity(files.len());
    for (n, f) in files.iter().enumerate() {
        let open = |p: &std::path::Path| -> Result<Library<ReadSeekSource<std::fs::File>>> {
            let file = std::fs::File::open(p).map_err(|_| Error::new("lib.err.io"));
            file.and_then(|x| Library::open(ReadSeekSource::new(x)?, CACHE_BYTES / files.len()))
                .map_err(|e| named(e, f))
        };
        let lib = open(f)?;
        if lib.is_indexed() {
            libs.push(lib);
            continue;
        }
        drop(lib);
        static COPIES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let serial = COPIES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let copy = std::env::temp_dir().join(format!(
            "mzlab-slim-{}-{serial}-{n}.mzlib",
            std::process::id()
        ));
        complete_copy(f, &copy, &mut copies).map_err(|e| named(e, f))?;
        libs.push(open(&copy)?);
    }
    match_set(libs, &files, request)
}

/// The temporary files of `match_files` that this run created (a path is added only after `private_new` made it, so a file that was already there is never removed),
/// removed when dropped. The scratch file of a completion is removed as soon as the completion ends: the disk holds the largest scratch, not their sum.
#[cfg(not(target_arch = "wasm32"))]
struct Copies(Vec<std::path::PathBuf>);

#[cfg(not(target_arch = "wasm32"))]
impl Drop for Copies {
    fn drop(&mut self) {
        for c in &self.0 {
            let _ = std::fs::remove_file(c);
        }
    }
}

/// A new file that only its owner can use (it holds data of a private library) and that never replaces an existing one or follows a link.
#[cfg(not(target_arch = "wasm32"))]
fn private_new(p: &std::path::Path) -> std::io::Result<std::fs::File> {
    let mut o = std::fs::File::options();
    o.read(true).write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    o.open(p)
}

/// The error of one library of a list says which file it is.
#[cfg(not(target_arch = "wasm32"))]
fn named(e: Error, file: &std::path::Path) -> Error {
    e.with("path", file.display())
}

/// Copies the slim file `from` to the new file `copy` and adds the Flash index there; `from` is never written.
#[cfg(not(target_arch = "wasm32"))]
fn complete_copy(from: &std::path::Path, copy: &std::path::Path, owned: &mut Copies) -> Result<()> {
    use crate::io::FileIo;
    let io_err = || Error::new("lib.err.io");
    let mut dst = private_new(copy).map_err(|_| io_err())?;
    owned.0.push(copy.to_path_buf());
    let mut src = std::fs::File::open(from).map_err(|_| io_err())?;
    std::io::copy(&mut src, &mut dst).map_err(|_| io_err())?;
    let io = FileIo::new(dst);
    let scratch_path = copy.with_extension("scratch");
    let scratch = private_new(&scratch_path).map_err(|_| io_err())?;
    owned.0.push(scratch_path.clone());
    let slim = crate::read::Library::open(io.clone(), crate::read::CACHE_BYTES / 4)?;
    let done =
        crate::build::complete_index(&slim, &mut io.clone(), FileIo::new(scratch)).map(|_| ());
    // the scratch handle is gone with the call: its file is not needed any more, on success and on error
    let _ = std::fs::remove_file(&scratch_path);
    done
}

#[cfg(not(target_arch = "wasm32"))]
fn match_set<S: crate::io::Source>(
    libs: Vec<crate::read::Library<S>>,
    files: &[std::path::PathBuf],
    request: &str,
) -> Result<String> {
    let set = LibSet::new(libs)?;
    let mut v: Value = serde_json::from_str(request).map_err(|_| bad("request"))?;
    if let Some(o) = v.as_object_mut().filter(|o| !o.contains_key("names")) {
        let names: Vec<Value> = files
            .iter()
            .map(|f| {
                Value::from(
                    f.file_stem()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                )
            })
            .collect();
        o.insert("names".into(), names.into());
    }
    match_text(&set, &v.to_string())
}
