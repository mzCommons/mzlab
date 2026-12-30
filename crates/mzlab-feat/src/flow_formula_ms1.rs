//! The text of `formula.ms1@1`: candidate formulas of each feature from the MS1 scan at the apex, in the file where the feature is largest (`untargeted::formula_id`). Takes names,
//! bytes and the parameters and returns the text: `flow run` (`mzlab-cli`) and the browser (`mzlab-feat-wasm`) run these functions. The browser reads one mzML per call (`ms1_rows`) and
//! joins the rows in the order of the table (`ms1_join`); `ms1_text` does the same over all the files. An `ion` the parameters leave out is the one of the polarity of the
//! MS1 scans of each file (`[M+H]+` or `[M-H]-`); a written `ion` of the other polarity is kept and its rows carry `warn.flow.formula.ion`. The isotope pattern is
//! compared at the resolving power the scan declares, which the row says (`r200`), else at the default of the formula search.

pub mod classes;

use mzlab_core::error::{Error, Result};
use mzlab_core::idxcycle::join_run;
use mzlab_core::idxread::Index;
use mzlab_core::json::{Out, Value};
use mzlab_core::mzml::{Run, Spectrum};
use mzlab_core::mzml_estimate;

use crate::flow_ms2::{num, read_table, Named, Table};
use crate::flow_src::Data;
use crate::sortc::SortC;
use crate::untargeted::formula_id::{identify, to_json, Opts};

fn param<'a>(params: &'a [(String, Value)], name: &str) -> Option<&'a Value> {
    params.iter().find(|(k, _)| k == name).map(|(_, v)| v)
}

/// The warning of the rows of a file whose MS1 scans lean to the other polarity than the written `ion`.
pub const WARN_ION: &str = "warn.flow.formula.ion";

fn opts(params: &[(String, Value)]) -> Opts {
    let mut o = Opts {
        z: param(params, "z").and_then(Value::f64).map(|z| z as i32),
        tol_ppm: num(params, "tol_ppm"),
        ..Opts::default()
    };
    o.elements = param(params, "elements")
        .and_then(Value::str)
        .map(String::from);
    if let Some(s) = param(params, "nitrogen").and_then(Value::str) {
        o.nitrogen = s.to_string();
    }
    o.rdb_min = num(params, "rdb_min");
    o.max_results = num(params, "max_results").max(1.0) as usize;
    o.finder.max_charge = num(params, "max_charge").max(1.0) as i32;
    o.finder.require_c13 = param(params, "require_c13")
        .and_then(Value::bool)
        .unwrap_or(true);
    o
}

fn written_ion(params: &[(String, Value)]) -> Option<&str> {
    param(params, "ion").and_then(Value::str)
}

fn sign_of(ion: &str) -> i8 {
    if ion.ends_with('-') {
        -1
    } else {
        1
    }
}

/// The polarity the MS1 scans of `run` lean to, 0 for an even mix or none said.
fn lean(run: &Run) -> i8 {
    let sum: i64 = run
        .spectra
        .iter()
        .filter(|s| s.level == 1)
        .map(|s| i64::from(s.polarity))
        .sum();
    sum.signum() as i8
}

/// The ion the rows of `run` are searched as, and whether they carry `WARN_ION`: the written one, else `[M-H]-` for a negative file and `[M+H]+` otherwise.
fn ion_of_file(params: &[(String, Value)], run: &Run) -> (String, bool) {
    let p = lean(run);
    match written_ion(params) {
        Some(i) => (i.to_string(), p != 0 && p != sign_of(i)),
        None if p < 0 => ("[M-H]-".to_string(), false),
        None => ("[M+H]+".to_string(), false),
    }
}

/// Whether the bytes are a `.mzidx` (the scan index `index.mzidx` writes) and not an mzML text.
fn is_index(d: &mut Data) -> Result<bool> {
    d.starts_with(b"MZIDX")
}

/// The MS1 scans of an index as a `Run` (all polarities, in scan order): the peaks of the sections `1/+`, `1/-`, `1/?` regrouped by scan.
fn run_of_index(d: &mut Data) -> Result<Run> {
    let size = d.len() as u64;
    let mut ix = Index::open(d.at(), size)?;
    let mut spectra: Vec<Spectrum> = Vec::new();
    for pol in [1i8, -1, 0] {
        let Some(si) = ix.own_of(1, Some(pol)) else {
            continue;
        };
        let ids = ix.arrays(si)?.scan_ids.clone();
        let n = ix.sections[si].n_peaks;
        let mut peaks: Vec<(Vec<f64>, Vec<f32>)> = vec![Default::default(); ids.len()];
        ix.each_peak(si, 0, n, |p, mz, it| {
            if let Some(e) = peaks.get_mut(p) {
                e.0.push(mz);
                e.1.push(it as f32);
            }
        })?;
        for (g, (mz, intensity)) in ids.iter().zip(peaks) {
            let Some(s) = (*g >= 0).then(|| ix.scans.get(*g as usize)).flatten() else {
                continue;
            };
            spectra.push(Spectrum {
                index: *g as usize,
                id: format!("scan={}", *g + 1),
                level: 1,
                rt: s.rt,
                polarity: s.polarity,
                profile: s.profile,
                filter: s.filter.clone(),
                precursor: None,
                mz,
                intensity,
                wide: None,
            });
        }
    }
    spectra.sortc_by(|a, b| a.index.cmp(&b.index));
    Ok(Run {
        spectra,
        ..Run::default()
    })
}

/// (scan index, resolving power) of the scans of `run` that declare one.
fn declared_res(file: &mut Data, run: &Run) -> Result<Vec<(usize, f64)>> {
    if is_index(file)? {
        let size = file.len() as u64;
        let ix = Index::open(file.at(), size)?;
        return Ok(ix
            .scans
            .iter()
            .enumerate()
            .filter_map(|(i, s)| Some((i, s.res.filter(|r| *r > 0.0)?)))
            .collect());
    }
    let extra = file.extras()?;
    if extra.len() != run.spectra.len() {
        return Ok(Vec::new());
    }
    let scans = run.spectra.iter().zip(extra);
    Ok(scans.filter_map(|(s, x)| Some((s.index, x.res?))).collect())
}

/// The bytes the MS1 scans of a file take in memory: the estimate of `mzml_estimate` for an mzML, the peaks of the MS1 sections (12 bytes each) for an index.
fn decoded_bytes(file: &mut Data, held: usize) -> Result<usize> {
    if !is_index(file)? {
        let x = file.inputs()?;
        return Ok(mzml_estimate::bytes(&x, held.max(file.len())));
    }
    let (size, own) = (file.len(), file.len() as u64);
    let ix = Index::open(file.at(), own)?;
    let peaks: u64 = [1i8, -1, 0]
        .iter()
        .filter_map(|p| ix.section_of(1, Some(*p)))
        .map(|si| ix.sections[si].n_peaks)
        .sum();
    Ok(held.max(size) + peaks as usize * 12)
}

fn stem(name: &str) -> &str {
    name.rsplit_once('.').map_or(name, |p| p.0)
}

/// The MS1 scan of `run` closest in RT to `rt` whose polarity is `sign` (or not said).
fn nearest_ms1(run: &Run, rt: f64, sign: i8) -> Option<(usize, Vec<f64>, Vec<f64>)> {
    let s = run
        .spectra
        .iter()
        .filter(|s| s.level == 1 && (s.polarity == 0 || s.polarity == sign))
        .min_by(|a, b| {
            (a.rt - rt)
                .abs()
                .total_cmp(&(b.rt - rt).abs())
                .then(a.index.cmp(&b.index))
        })?;
    Some((
        s.index,
        s.mz.clone(),
        s.intensity.iter().map(|v| *v as f64).collect(),
    ))
}

/// For each row of the table the index in `names` of the file it reads: the one where its area is largest, or the only file.
fn file_of_rows(t: &Table, names: &[&str]) -> Result<Vec<usize>> {
    t.rows
        .iter()
        .map(|row| {
            let area = |k: usize| {
                row.get(k)
                    .map(String::as_str)
                    .unwrap_or("")
                    .parse::<f64>()
                    .unwrap_or(0.0)
            };
            let best = t.areas.iter().fold(None, |b: Option<&(String, usize)>, a| {
                if b.is_none_or(|b| area(a.1) > area(b.1)) {
                    Some(a)
                } else {
                    b
                }
            });
            best.and_then(|b| names.iter().position(|n| stem(n) == b.0))
                .or(if names.len() == 1 { Some(0) } else { None })
                // a table that records no sample name is read in the order of its files
                .or(best
                    .filter(|b| b.0.is_empty() && t.areas.len() == names.len())
                    .and_then(|b| t.areas.iter().position(|a| a.1 == b.1)))
                .ok_or_else(|| {
                    Error::new("err.flow.formula.file")
                        .with("column", best.map_or("", |b| b.0.as_str()))
                        .with(
                            "files",
                            names.iter().map(|n| stem(n)).collect::<Vec<_>>().join(", "),
                        )
                })
        })
        .collect()
}

/// The object of one feature of the output, from the MS1 scan of its file.
fn row_text(
    o: &Opts,
    warn: bool,
    (t, n): (&Table, usize),
    name: &str,
    (run, res): (&Run, &[(usize, f64)]),
) -> Result<String> {
    let row = &t.rows[n];
    let cell = |k: usize| row.get(k).map(String::as_str).unwrap_or("");
    let (mz, rt) = (
        cell(t.mz).parse::<f64>().unwrap_or(f64::NAN),
        cell(t.rt).parse::<f64>().unwrap_or(f64::NAN),
    );
    let sign = sign_of(&o.ion);
    let mut out = Out::default();
    out.raw("{\"id\":")
        .str(cell(t.id))
        .raw(",\"mz\":")
        .num(mz)
        .raw(",\"rt\":")
        .num(rt);
    out.raw(",\"file\":").str(stem(name));
    out.raw(",\"ion\":").str(&o.ion);
    // the limits the user wrote, so that a later wider search (`formula.ms2`) stays inside them
    if let Some(e) = &o.elements {
        out.raw(",\"elements\":").str(e);
    }
    if o.nitrogen != "none" {
        out.raw(",\"nitrogen\":").str(&o.nitrogen);
    }
    if o.rdb_min != 0.0 {
        out.raw(",\"rdb_min\":").num(o.rdb_min);
    }
    if warn {
        out.raw(",\"warning\":").str(WARN_ION);
    }
    match nearest_ms1(run, rt, sign) {
        None => {
            out.raw(",\"error\":\"err.flow.formula.scan\"}");
        }
        Some((scan, m, y)) => {
            out.raw(",\"scan\":").int(scan as i64);
            let mut o = o.clone();
            if let Some((_, r)) = res.iter().find(|(i, _)| *i == scan) {
                o.r200 = *r;
                out.raw(",\"r200\":").num(*r);
            }
            match identify(&m, &y, mz, &o) {
                Ok(r) => {
                    // Preserve the pre-limit count when the displayed list could imply uniqueness.
                    if r.candidates.len() == 1 && r.n_candidates > 1 {
                        out.raw(",\"n_candidates\":").int(r.n_candidates as i64);
                    }
                    out.raw(",\"result\":").raw(&to_json(&r)).raw("}");
                }
                // a wrong parameter stops the step; a feature the search cannot treat is recorded
                Err(e) if e.key == "err.formulaId.param" || e.key == "err.comp.ion" => {
                    return Err(e)
                }
                Err(e) => {
                    out.raw(",\"error\":").str(e.key);
                    // a grid over the limit says how many rows it had and the limit, for the note of the feature
                    let grid = if e.key == "err.comp.many" {
                        &e.params[..]
                    } else {
                        &[]
                    };
                    for (name, key) in [("n", "grid"), ("max", "max_grid")] {
                        if let Some((_, v)) = grid.iter().find(|(k, _)| *k == name) {
                            out.raw(",\"").raw(key).raw("\":").raw(v);
                        }
                    }
                    out.raw("}");
                }
            }
        }
    }
    Ok(out.0)
}

/// The objects of the features that read the file `file.0` of `names` (`file.1` are its bytes), with their position in the table. A file no feature reads is not parsed;
/// one whose decoding (`mzml_estimate`, with `held` bytes of files in memory, at least its own) does not fit in `cap` bytes is refused with `error.memoryBudget` (phase `read`).
pub fn ms1_rows(
    params: &[(String, Value)],
    features: &[u8],
    names: &[&str],
    file: (usize, &[u8]),
    held_cap: (usize, usize),
) -> Result<Vec<(usize, String)>> {
    ms1_rows_of(
        params,
        features,
        names,
        (file.0, &mut Data::Bytes(file.1)),
        held_cap,
    )
}

/// `ms1_rows` over a file that is bytes or blocks (`Data`): the browser reads it in blocks, after the estimate, and never holds it whole.
pub fn ms1_rows_of(
    params: &[(String, Value)],
    features: &[u8],
    names: &[&str],
    file: (usize, &mut Data),
    (held, cap): (usize, usize),
) -> Result<Vec<(usize, String)>> {
    let t = read_table(features)?;
    let (mut o, mine) = (opts(params), file_of_rows(&t, names)?);
    let rows: Vec<usize> = (0..mine.len()).filter(|n| mine[*n] == file.0).collect();
    if rows.is_empty() {
        return Ok(Vec::new());
    }
    mzml_estimate::check(decoded_bytes(file.1, held)?, cap)?;
    let mut run = if is_index(file.1)? {
        run_of_index(file.1)?
    } else {
        file.1.run()?
    };
    let res = declared_res(file.1, &run)?;
    join_run(&mut run);
    let warn;
    (o.ion, warn) = ion_of_file(params, &run);
    rows.into_iter()
        .map(|n| Ok((n, row_text(&o, warn, (&t, n), names[file.0], (&run, &res))?)))
        .collect()
}

/// The `formulas/1` text from the objects of the features in the order of the table.
pub fn ms1_join(rows: &[String]) -> String {
    let mut out = Out::default();
    out.raw("{\"format\":\"formulas/1\",\"step\":\"formula.ms1@1\",\"algorithm\":\"compose_isotopes\",\"features\":[");
    out.raw(&rows.join(",")).raw("]}");
    out.0
}

/// `formula.ms1`: for each feature the MS1 scan at the apex, in the file where the feature is largest, goes to `formula_id::identify`. All the files are in memory
/// while each is decoded, in `cap` bytes.
pub fn ms1_text(
    params: &[(String, Value)],
    features: &[u8],
    files: &[Named],
    cap: usize,
) -> Result<String> {
    let held = files.iter().map(|f| f.1.len()).sum();
    let names: Vec<&str> = files.iter().map(|f| f.0).collect();
    let t = read_table(features)?;
    file_of_rows(&t, &names)?;
    let mut rows = vec![String::new(); t.rows.len()];
    for (k, f) in files.iter().enumerate() {
        for (n, s) in ms1_rows(params, features, &names, (k, f.1), (held, cap))? {
            rows[n] = s;
        }
    }
    Ok(ms1_join(&rows))
}

#[cfg(test)]
#[path = "flow_formula_ms1_tests.rs"]
mod tests;
