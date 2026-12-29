//! The text of `spectra.ms2@1`: the MS2 scans of mzML files (DDA) as an MGF `spectra` file, with the precursor, charge, RT and the precursor intensity of every scan; with
//! `dia_pseudo` the pseudo spectra of the features of a table (`dia`). Takes names and bytes and returns the text: `flow run` (`mzlab-cli`) and the browser (`mzlab-feat-wasm`)
//! run this one function. The MGF feeds `spectra.match` and `formula.ms2`.

use crate::dia::{pseudo_ms2, DiaParams, DiaScan, Prec};
use crate::flow_ms2_index::FeatureIndex;
use mzlab_core::error::{Error, Result};
use mzlab_core::isolated_ion::{isolated_ion_of, isotope_reach};
use mzlab_core::json::Value;
use mzlab_core::lockmass::{function, Head, Scans};
use mzlab_core::mzml::{Run, Spectrum};
use mzlab_core::mzml_estimate;

use crate::flow_src::Extra;
pub use crate::flow_src::{manifest_of, Data, Source};

/// A file the step reads: its name and its bytes.
pub type Named<'a> = (&'a str, &'a [u8]);

/// The feature table as the CSV "full": header and rows; the area columns are `datafile:NAME:area`.
pub struct Table {
    pub id: usize,
    pub mz: usize,
    pub rt: usize,
    /// The columns of the edges of the peak (`rt_range:min`, `rt_range:max`), when the table has them.
    pub edges: Option<(usize, usize)>,
    pub charge: Option<usize>,
    pub areas: Vec<(String, usize)>,
    pub rows: Vec<Vec<String>>,
}

/// The table of a `.mzfeat` as `Table`, with the cells the CSV "full" of `export.table_csv` writes (same digits), so both wirings give the same rows. The sample of a
/// column is the stem of the input name the table records; a table that records none has no named area, and the files are then matched by position.
fn from_mzfeat(bytes: &[u8]) -> Result<Table> {
    use crate::export::{area_text, fix};
    let (t, meta) = crate::store_read::read_table(bytes)?;
    let names = crate::store_read::input_names(&meta);
    let areas = (0..t.n_files)
        .map(|k| {
            (
                names.get(k).map_or(String::new(), |n| stem(n).to_string()),
                6 + k,
            )
        })
        .collect();
    let edge = |v: &[f32], r: usize| {
        let x = v.get(r).copied().filter(|x| x.is_finite());
        x.map_or(String::new(), |x| fix(f64::from(x), 4))
    };
    let rows = (0..t.len())
        .map(|r| {
            let mut row = vec![
                t.id(r).to_string(),
                fix(t.mz[r], 5),
                fix(t.rt[r], 4),
                edge(&t.meta.rt_lo, r),
                edge(&t.meta.rt_hi, r),
                t.meta.charge.get(r).map_or(String::new(), i8::to_string),
            ];
            row.extend((0..t.n_files).map(|k| area_text(crate::norm::measured(&t, r, k))));
            row
        })
        .collect();
    Ok(Table {
        id: 0,
        mz: 1,
        rt: 2,
        edges: Some((3, 4)),
        charge: Some(5),
        areas,
        rows,
    })
}

pub fn read_table(bytes: &[u8]) -> Result<Table> {
    if bytes.starts_with(b"MZFEAT") {
        return from_mzfeat(bytes);
    }
    let text = mzlab_core::csv_safe::decoded(bytes);
    let text = mzlab_core::csv_safe::sheet(&text);
    let mut lines = mzlab_core::csv_safe::records(&text)
        .filter(|(_, l)| !l.trim().is_empty())
        .map(|(_, l)| crate::lists::csv::split(l, ','));
    let head = lines.next().unwrap_or_default();
    let col = |n: &str| {
        head.iter()
            .position(|h| h.eq_ignore_ascii_case(n))
            .ok_or_else(|| Error::new("err.flow.formula.table").with("column", n))
    };
    let areas = head
        .iter()
        .enumerate()
        .filter_map(|(k, h)| {
            h.strip_prefix("datafile:")?
                .strip_suffix(":area")
                .map(|n| (n.to_string(), k))
        })
        .collect();
    Ok(Table {
        id: col("id")?,
        mz: col("mz")?,
        rt: col("rt")?,
        edges: col("rt_range:min").ok().zip(col("rt_range:max").ok()),
        charge: col("charge").ok(),
        areas,
        rows: lines.collect(),
    })
}

/// The parameters of the step that change the text; a missing one has the default of the descriptor.
#[derive(Debug, Clone, PartialEq)]
pub struct Ms2Params {
    pub min_intensity: f64,
    pub max_isolation: Option<f64>,
    pub tol_da: f64,
    pub rt_tol: f64,
    pub dia_pseudo: bool,
    pub dia_min_corr: f64,
    pub dia_min_points: f64,
    pub dia_frag_ppm: f64,
    /// Bytes the step may hold: the files, what decoding one of them asks for and the text (`mzml_estimate`); past it, `error.memoryBudget` (phase `read`).
    pub cap: usize,
}

impl Ms2Params {
    /// From the resolved parameters of the step (`Job::resolved.params`, or the parameters the page merged with the defaults).
    pub fn from_params(params: &[(String, Value)]) -> Ms2Params {
        let get = |name: &str| params.iter().find(|(k, _)| k == name).map(|(_, v)| v);
        let num = |name: &str| get(name).and_then(Value::f64);
        Ms2Params {
            min_intensity: num("min_intensity").unwrap_or(0.0),
            max_isolation: num("max_isolation"),
            tol_da: num("tol_da").unwrap_or(0.02),
            rt_tol: num("rt_tol").unwrap_or(0.2),
            dia_pseudo: get("dia_pseudo").and_then(Value::bool) == Some(true),
            dia_min_corr: num("dia_min_corr").unwrap_or(0.9),
            dia_min_points: num("dia_min_points").unwrap_or(5.0),
            dia_frag_ppm: num("dia_frag_ppm").unwrap_or(10.0),
            cap: usize::MAX,
        }
    }
}

impl Ms2Params {
    /// From the object the page sends: the parameters of the step merged with the defaults of its descriptor.
    pub fn from_json(text: &str) -> Result<Ms2Params> {
        Ok(Ms2Params::from_params(&json_params(text)?))
    }
}

/// The parameters of a step as the object the page sends (the parameters merged with the defaults of the descriptor); anything else is no parameter.
pub fn json_params(text: &str) -> Result<Vec<(String, Value)>> {
    match mzlab_core::json::parse(text.as_bytes())? {
        Value::Obj(o) => Ok(o),
        _ => Ok(Vec::new()),
    }
}

/// A number parameter of a step; 0 when it is absent (the descriptor gives every one a default).
pub fn num(params: &[(String, Value)], name: &str) -> f64 {
    params
        .iter()
        .find(|(k, _)| k == name)
        .and_then(|(_, v)| v.f64())
        .unwrap_or(0.0)
}

fn stem(name: &str) -> &str {
    name.rsplit_once('.').map_or(name, |p| p.0)
}

/// Widest isolation window written with a spectrum (Da): a wider one is a DIA window, whose middle is no ion.
pub(crate) const WIDEST: f64 = 5.0;

/// The line that tells the library search what the scan isolated, only when the window holds an isotope peak of the precursor (`mzlab_lib::isofold`).
pub(crate) fn window_line(prec: f64, charge: Option<i64>, w: (f64, f64)) -> Option<String> {
    isotope_reach(prec, charge, w).filter(|_| w.1 - w.0 <= WIDEST)?;
    Some(format!("ISOLATION_WINDOW={:.4} {:.4}", w.0, w.1))
}

fn record(
    out: &mut String,
    (title, id): (&str, &str),
    (s, ion): (&Spectrum, Option<f64>),
    e: Extra,
    peaks: &[(f64, f64)],
) {
    let (sign, mode) = match s.polarity {
        1 => ('+', "Positive"),
        -1 => ('-', "Negative"),
        _ => ('+', ""),
    };
    out.push_str(&format!(
        "BEGIN IONS\nTITLE={title}\nSPECTRUMID={id}\nPEPMASS={:.5}",
        ion.unwrap_or(0.0)
    ));
    out.push_str(&format!(
        "\nRTINSECONDS={:.3}\nSCANS={}\nMSLEVEL=2\n",
        s.rt * 60.0,
        s.index + 1
    ));
    // a field of its own: mzmine and MS-DIAL read no precursor at all from a `PEPMASS` with two numbers
    if let Some(i) = e.prec_int {
        out.push_str(&format!("PRECURSOR_INTENSITY={i:.1}\n"));
    }
    if id != title {
        out.push_str(&format!("FEATURE_ID={id}\n"));
    }
    if let Some(c) = e.charge.filter(|c| *c > 0) {
        out.push_str(&format!("CHARGE={c}{sign}\n"));
    }
    if !mode.is_empty() {
        out.push_str(&format!("IONMODE={mode}\n"));
    }
    if let Some(l) = ion
        .zip(e.iso)
        .and_then(|(p, w)| window_line(p, e.charge, w))
    {
        out.push_str(&l);
        out.push('\n');
    }
    for (m, i) in peaks {
        out.push_str(&format!("{m:.5} {i:.1}\n"));
    }
    out.push_str("END IONS\n");
}

/// The id of the feature of the table that a scan belongs to: present in this file (area above zero), RT and precursor within the tolerances, the closest
/// in m/z (the first row on a tie), found through the m/z order of `FeatureIndex`.
fn feature_of(
    t: &Table,
    idx: &FeatureIndex,
    file: &str,
    (ion, rt): (Option<f64>, f64),
    tol: (f64, f64),
) -> Option<String> {
    let prec = ion?;
    let area = t.areas.iter().position(|a| a.0 == file);
    let row = idx.find(area, prec, rt, tol).0?;
    t.rows[row].get(t.id).cloned()
}

/// Runs the step of `job` on the mzML files and returns the MGF text: files in the given order, scans in file order, `TITLE` `<file>.<scan>`.
/// `SPECTRUMID` (the query id of `spectra.match`) is the same, or with a feature table the id of the feature of the scan, and the scans of no feature go.
pub fn ms2_text(p: &Ms2Params, files: &[Named], features: Option<&[u8]>) -> Result<String> {
    let mut srcs: Vec<Source> = files.iter().map(|f| (f.0, Data::Bytes(f.1))).collect();
    ms2_text_of(p, &mut srcs, features)
}

/// `ms2_text` over files that are bytes or blocks (`Data`): the browser reads an mzML in blocks from OPFS, so the estimate is asked before any of it is
/// read into memory and the file is never held whole. Same text as `ms2_text` for the same bytes.
pub fn ms2_text_of(p: &Ms2Params, files: &mut [Source], features: Option<&[u8]>) -> Result<String> {
    let floor = p.min_intensity;
    let widest = p.max_isolation;
    let tol = (p.tol_da, p.rt_tol);
    let table = features.map(read_table).transpose()?;
    let text_bytes = fits(p, files)?;
    if p.dia_pseudo {
        let table =
            table.ok_or_else(|| Error::new("err.flow.port.missing").with("port", "features"))?;
        return dia_text(p, files, &table, tol.1);
    }
    let index = table.as_ref().map(FeatureIndex::new);
    let mut out = String::new();
    for ((name, data), reserve) in files.iter_mut().zip(text_bytes) {
        // the text is reserved once from its bound, not grown by doubling (a copy of it at each step)
        out.reserve_exact(reserve);
        let run = data.run()?;
        let extra = data.extras()?;
        let extra = if extra.len() == run.spectra.len() {
            extra
        } else {
            vec![Extra::default(); run.spectra.len()]
        };
        for (s, e) in run.spectra.iter().zip(extra) {
            if s.level != 2 || s.precursor.is_none() {
                continue;
            }
            let ion = isolated_ion_of(s.precursor, e.target, e.offsets, &s.filter, e.charge);
            if widest.zip(e.width).is_some_and(|(max, w)| w > max) {
                continue;
            }
            let title = format!("{}.{}", stem(name), s.index + 1);
            let id = match &table {
                Some(t) => {
                    match feature_of(t, index.as_ref().unwrap(), stem(name), (ion, s.rt), tol) {
                        Some(id) => id,
                        None => continue,
                    }
                }
                None => title.clone(),
            };
            let peaks: Vec<(f64, f64)> = (0..s.mz.len())
                .map(|i| (s.mz[i], s.intensity_f64(i)))
                .filter(|p| p.1 >= floor && p.1 > 0.0)
                .collect();
            if !peaks.is_empty() {
                record(&mut out, (&title, &id), (s, ion), e, &peaks);
            }
        }
    }
    if out.is_empty() && files.is_empty() {
        return Err(Error::new("err.flow.port.missing").with("port", "source"));
    }
    Ok(out)
}

/// `Ok` with the bound of the text of each file when every file, decoded with all of them in memory, fits in `p.cap` with the text of the files before it
/// (reserved, and copied once when it grows), else `error.memoryBudget` (phase `read`) before anything is decoded.
fn fits(p: &Ms2Params, files: &mut [Source]) -> Result<Vec<usize>> {
    let held: usize = files.iter().map(|f| f.1.len()).sum();
    let mut before = 0;
    let mut bounds = Vec::with_capacity(files.len());
    for (_, data) in files.iter_mut() {
        let x = data.inputs()?;
        let text = if p.dia_pseudo {
            mzml_estimate::f64_copy_bytes(&x)
        } else {
            mzml_estimate::mgf_bytes(&x)
        };
        mzml_estimate::check(mzml_estimate::bytes(&x, held) + 2 * before + text, p.cap)?;
        before += text;
        bounds.push(if p.dia_pseudo { 0 } else { text });
    }
    Ok(bounds)
}

/// The charge without sign of every row, 0 when it is not known.
fn charges(t: &Table) -> Vec<u32> {
    let of = |r: &Vec<String>| r.get(t.charge?)?.parse::<i32>().ok();
    t.rows
        .iter()
        .map(|r| of(r).map_or(0, i32::unsigned_abs))
        .collect()
}

/// The highest charge a row of unknown charge can have: 1 in a table of small molecules (under a quarter of the known charges are 2 or more). With more of them, or
/// no known charge, nothing says it (0).
fn unknown_charge(z: &[u32]) -> u32 {
    let count = |least: u32| z.iter().filter(|z| **z >= least).count();
    u32::from(count(2) * 4 < count(1))
}

/// The features of the table present in the file `file` (area above zero) as precursors, and their charges. The RT range is `rt ± rt_tol`, wider when the peak of the
/// table is; the edges of that peak, when the row has them, say which peak of the range is the feature.
fn precursors(t: &Table, file: &str, rt_tol: f64) -> (Vec<Prec>, Vec<u32>) {
    let num = |row: &Vec<String>, k: usize| row.get(k).and_then(|v| v.parse::<f64>().ok());
    let area = t.areas.iter().find(|a| a.0 == file).map(|a| a.1);
    let all = charges(t);
    let unknown = unknown_charge(&all);
    let (mut precs, mut known) = (Vec::new(), Vec::new());
    for (r, &charge) in t.rows.iter().zip(&all) {
        let (Some(mz), Some(rt), Some(id)) = (num(r, t.mz), num(r, t.rt), r.get(t.id)) else {
            continue;
        };
        if area.is_some_and(|k| !num(r, k).is_some_and(|a| a > 0.0)) {
            continue;
        }
        let edges = t
            .edges
            .and_then(|(a, b)| num(r, a).zip(num(r, b)))
            .filter(|(a, b)| a < b);
        // half a width of baseline on each side of a peak wider than the tolerance
        let (lo, hi) = edges.map_or((rt, rt), |(a, b)| (1.5 * a - 0.5 * b, 1.5 * b - 0.5 * a));
        precs.push(Prec {
            id: id.clone(),
            mz,
            max_charge: if charge == 0 { unknown } else { charge },
            rt_lo_s: lo.min(rt - rt_tol) * 60.0,
            rt_hi_s: hi.max(rt + rt_tol) * 60.0,
            peak_s: edges.map(|(a, b)| (a * 60.0, b * 60.0)),
        });
        known.push(charge);
    }
    (precs, known)
}

/// Whether each scan of the run is a reference scan of a Waters lock mass: they take no part in the pseudo spectra.
fn lock_scans(run: &Run, extra: &[Extra]) -> Vec<bool> {
    // the survey window as the scan table takes it: the union over the first 50 survey scans
    let surveys = run.spectra.iter().zip(extra).filter(|x| x.0.level == 1);
    let window = surveys
        .take(50)
        .filter_map(|x| x.1.scan_window)
        .reduce(|p, q| (p.0.min(q.0), p.1.max(q.1)));
    let head = |k: usize| {
        let (s, e) = (&run.spectra[k], &extra[k]);
        Head {
            function: function(&s.id),
            level: s.level,
            typed: false,
            rt: s.rt,
            // an MS2 that declares no isolation let every ion of its scan window through
            iso: e.iso.or(e.scan_window),
            ce: e.ce,
        }
    };
    let scans = Scans {
        n: run.spectra.len(),
        head: &head,
        window,
    };
    let found = scans.lock_functions(&mut |k| {
        let s = &run.spectra[k];
        let peaks = s.mz.iter().zip(&s.intensity);
        peaks.max_by(|x, y| x.1.total_cmp(y.1)).map(|p| *p.0)
    });
    let is_lock = |s: &Spectrum| function(&s.id).is_some_and(|f| found.contains(&f));
    run.spectra.iter().map(is_lock).collect()
}

/// The MS1 and MS2 scans of the run without its lock mass; `ints` are the intensities of every scan.
fn dia_scans<'a>(run: &'a Run, extra: &[Extra], ints: &'a [Vec<f64>]) -> Vec<DiaScan<'a>> {
    run.spectra
        .iter()
        .zip(extra)
        .zip(ints)
        .zip(lock_scans(run, extra))
        .filter(|(((s, _), _), lock)| (s.level == 1 || s.level == 2) && !*lock)
        .map(|(((s, e), int), _)| DiaScan {
            rt_s: s.rt * 60.0,
            level: s.level,
            pol: s.polarity.signum(),
            iso: if s.level == 2 { e.iso } else { None },
            ce: e.ce,
            mz: &s.mz,
            int,
        })
        .collect()
}

/// With `dia_pseudo`: one record per feature with a pseudo spectrum (`dia::pseudo_ms2`), `TITLE` `<file>.<id>.pseudo`, `PEPMASS` the m/z of the feature,
/// `RTINSECONDS` the apex. A feature takes part for a file where its area is above zero.
fn dia_text(m: &Ms2Params, files: &mut [Source], t: &Table, rt_tol: f64) -> Result<String> {
    let p = DiaParams {
        min_corr: m.dia_min_corr,
        min_points: m.dia_min_points as usize,
        frag_ppm: m.dia_frag_ppm,
        ..DiaParams::default()
    };
    let mut out = String::new();
    for (name, data) in files.iter_mut() {
        let run = data.run()?;
        let extra = data.extras()?;
        let extra = if extra.len() == run.spectra.len() {
            extra
        } else {
            vec![Extra::default(); run.spectra.len()]
        };
        let ints: Vec<Vec<f64>> = run
            .spectra
            .iter()
            .map(|s| (0..s.mz.len()).map(|i| s.intensity_f64(i)).collect())
            .collect();
        let scans = dia_scans(&run, &extra, &ints);
        let (precs, known) = precursors(t, stem(name), rt_tol);
        for ps in pseudo_ms2(&scans, &precs, &p) {
            let Some(k) = precs.iter().position(|q| q.id == ps.id) else {
                continue;
            };
            let at = run
                .spectra
                .iter()
                .find(|s| s.level == 2 && s.rt * 60.0 == ps.apex_rt_s);
            let head = Spectrum {
                index: at.map_or(0, |s| s.index),
                level: 2,
                rt: ps.apex_rt_s / 60.0,
                polarity: at.map_or(0, |s| s.polarity),
                precursor: Some(precs[k].mz),
                ..Spectrum::default()
            };
            let peaks: Vec<(f64, f64)> = ps.peaks.iter().map(|q| (q.0, q.1)).collect();
            let title = format!("{}.{}.pseudo", stem(name), ps.id);
            record(
                &mut out,
                (&title, &ps.id),
                (&head, head.precursor),
                Extra {
                    charge: Some(known[k].into()),
                    ..Extra::default()
                },
                &peaks,
            );
        }
    }
    if out.is_empty() && files.is_empty() {
        return Err(Error::new("err.flow.port.missing").with("port", "source"));
    }
    Ok(out)
}

#[cfg(test)]
#[path = "flow_ms2_tests.rs"]
mod tests;
