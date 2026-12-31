//! `qc.mass_accuracy`: how well each file was calibrated, measured on ions that are known to be there (the lab background list, the internal standards and the standards of the user),
//! and, if asked, the m/z of a feature table corrected with what was measured. Raw data and indexes are only read; the table is the one thing that can be written, as a copy.
//! Everything here is arithmetic over the peak tables of the indexes, so the native command and the browser run the same code (`run`). The method of the fit is one module per
//! method (`ols`, `huber`, `ransac`; `offset`, `linear_mz`, `linear_mz_rt`), chosen by enum in `fit`. Contract: `docs/schemi/massacc-1.json`, `docs/agenti/qc-mass.md`.

mod analyse;
mod correct;
pub mod fit;
mod huber;
mod istd;
mod linear_mz;
mod linear_mz_rt;
pub mod measure;
mod offset;
mod ols;
mod ransac;
pub mod refs;
mod report;
pub mod tolerance;

use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_core::json::Value;

pub use analyse::{FileResult, Point};
pub use fit::{Model, Robust};
pub use refs::{RefIon, Role};

use istd::area_rsd;

/// The parameters of the step (defaults of the descriptor).
#[derive(Clone, Debug, PartialEq)]
pub struct Params {
    pub search_ppm: f64,
    pub min_intensity: f64,
    pub min_refs: usize,
    pub robust: Robust,
    pub model: Model,
    pub warn_offset_ppm: f64,
    pub warn_spread_ppm: f64,
    pub warn_is_rt_min: f64,
    pub warn_is_area_rsd: f64,
}

impl Default for Params {
    fn default() -> Params {
        Params {
            search_ppm: 20.0,
            min_intensity: 1e4,
            min_refs: 5,
            robust: Robust::Huber,
            model: Model::None,
            warn_offset_ppm: 3.0,
            warn_spread_ppm: 2.0,
            warn_is_rt_min: 0.1,
            warn_is_area_rsd: 0.2,
        }
    }
}

impl Params {
    /// The parameters from an object of the resolved ones (`[(name, value)]`); one that is missing keeps its default, one that is wrong is `err.flow.param.type`.
    pub fn from_value(v: &Value) -> Result<Params> {
        let mut p = Params::default();
        // the step's id stands for the instance: the page and the app ask without a plan
        let bad = |name: &str| {
            Error::new("err.flow.param.type")
                .with("instance", "qc.mass_accuracy")
                .with("param", name)
                .with(
                    "detail",
                    v.get(name)
                        .map(mzlab_core::flow::value_text)
                        .unwrap_or_default(),
                )
        };
        let num = |name: &str, into: &mut f64| -> Result<()> {
            match v.get(name) {
                None => Ok(()),
                Some(x) => x
                    .f64()
                    .filter(|n| n.is_finite() && *n >= 0.0)
                    .map(|n| *into = n)
                    .ok_or_else(|| bad(name)),
            }
        };
        num("search_ppm", &mut p.search_ppm)?;
        num("min_intensity", &mut p.min_intensity)?;
        num("warn_offset_ppm", &mut p.warn_offset_ppm)?;
        num("warn_spread_ppm", &mut p.warn_spread_ppm)?;
        num("warn_is_rt_min", &mut p.warn_is_rt_min)?;
        num("warn_is_area_rsd", &mut p.warn_is_area_rsd)?;
        let mut refs = p.min_refs as f64;
        num("min_refs", &mut refs)?;
        p.min_refs = refs as usize;
        if let Some(x) = v.get("robust") {
            p.robust = x
                .str()
                .and_then(Robust::parse)
                .ok_or_else(|| bad("robust"))?;
        }
        if let Some(x) = v.get("model") {
            p.model = x.str().and_then(Model::parse).ok_or_else(|| bad("model"))?;
        }
        Ok(p)
    }
}

/// A file of the check: the name it is reported under, whether the samples mark it as holding the internal standards, and the lock mass its method declares
/// (`measure::lock_mass`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FileSpec {
    pub name: String,
    pub istd: bool,
    pub lock_mass: Option<Value>,
}

/// What a run made.
#[derive(Debug)]
pub struct Outcome {
    /// `massacc/1`.
    pub json: String,
    /// The table with its m/z corrected, only when the model is not `none` and a table was given.
    pub table: Option<Vec<u8>>,
    /// The warning keys of the whole run, sorted, once each.
    pub warnings: Vec<String>,
}

/// The order the warnings are listed in.
const WARNINGS: [&str; 5] = [
    "warn.qc.mass.offset",
    "warn.qc.mass.spread",
    "warn.qc.mass.is_rt",
    "warn.qc.mass.is_area",
    "warn.qc.mass.few_refs",
];

fn sort_warnings(w: &mut Vec<&'static str>) {
    *w = WARNINGS.iter().copied().filter(|k| w.contains(k)).collect();
}

/// `run` from what a caller has: the (name, SHA-256) of each file (empty: the one its index has; for an index of a copy, the one of the file before it), the `method/1` text of each file (`""` or a missing entry when the caller has none), the samples document,
/// the lab list, the CSV of the user. The native command and the browser both call this one.
#[allow(clippy::too_many_arguments)]
pub fn check<R: ReadAt, T: ReadAt>(
    open: &mut dyn FnMut(usize) -> Result<Index<R>>,
    names: &[(String, String)],
    methods: &[&str],
    samples: Option<&[u8]>,
    contaminants: &[u8],
    csv: Option<&[u8]>,
    table: Option<(&mut T, u64)>,
    p: &Params,
) -> Result<Outcome> {
    // refused before the long reading, not after it
    let rows = samples.map(mzlab_core::samples::from_json).transpose()?;
    let listed = |sha: &str| rows.iter().flatten().any(|r| r.sha256 == sha);
    let refs = refs::prepare(refs::references(contaminants, csv)?, p.search_ppm);
    let measured = measure_all(open, names.len(), &refs, p)?;
    // a file goes by the SHA-256 of its index when the samples list it or the caller gives no other (the one of the file before `spectra.centroid`): by name
    // alone, two exchanged names would exchange the flag too
    let known: Vec<(String, String)> = names
        .iter()
        .zip(&measured)
        .map(|((name, sha), m)| {
            let own = m.first().map_or("", |m| m.sha256.as_str());
            (
                name.clone(),
                if sha.is_empty() || (!own.is_empty() && listed(own)) {
                    own
                } else {
                    sha
                }
                .to_string(),
            )
        })
        .collect();
    let (flags, by_name) = flags_of(samples, &known)?;
    let files: Vec<FileSpec> = names
        .iter()
        .zip(flags)
        .enumerate()
        .map(|(k, ((name, _), istd))| FileSpec {
            name: name.clone(),
            istd,
            lock_mass: methods.get(k).and_then(|m| measure::lock_mass(m)),
        })
        .collect();
    let mut out = judge(&files, &refs, &measured, table, p)?;
    out.json = crate::samples::with_by_name(out.json, &by_name);
    Ok(out)
}

/// The standard of one compound over the files: how much its area varies.
#[derive(Clone, Debug, PartialEq)]
pub struct IstdBatch {
    pub name: String,
    pub n: usize,
    pub median_area: f64,
    pub rsd: Option<f64>,
}

/// The check over every file: `open(k)` gives the index of file `k` (called once each, in order). `refs` are the references before `refs::prepare`. `table` is the `.mzfeat` to correct
/// (read only when `model` is not `none`).
pub fn run<R: ReadAt, T: ReadAt>(
    open: &mut dyn FnMut(usize) -> Result<Index<R>>,
    files: &[FileSpec],
    refs: Vec<RefIon>,
    table: Option<(&mut T, u64)>,
    p: &Params,
) -> Result<Outcome> {
    let refs = refs::prepare(refs, p.search_ppm);
    let measured = measure_all(open, files.len(), &refs, p)?;
    judge(files, &refs, &measured, table, p)
}

/// What the `n` files hold of `refs`, one file open at a time.
fn measure_all<R: ReadAt>(
    open: &mut dyn FnMut(usize) -> Result<Index<R>>,
    n: usize,
    refs: &[RefIon],
    p: &Params,
) -> Result<Vec<Vec<measure::FileMeasure>>> {
    (0..n)
        .map(|k| measure::measure(&mut open(k)?, refs, p))
        .collect()
}

/// The results of the files from their measures, the table corrected and the report.
fn judge<T: ReadAt>(
    files: &[FileSpec],
    refs: &[RefIon],
    measured: &[Vec<measure::FileMeasure>],
    table: Option<(&mut T, u64)>,
    p: &Params,
) -> Result<Outcome> {
    let mut results: Vec<FileResult> = Vec::with_capacity(files.len());
    for (spec, m) in files.iter().zip(measured) {
        // a file that switches polarity gives one result per polarity, each with its own fit
        results.extend(m.iter().map(|m| analyse::analyse_file(spec, m, refs, p)));
    }
    let batch = batch_of(&mut results, refs, p);
    let has_table = table.is_some();
    let (corrected, used) = match (table, p.model) {
        (Some((t, size)), m) if m != Model::None => {
            let (bytes, used) = correct::correct(t, size, &results)?;
            (Some(bytes), used)
        }
        _ => (None, vec![false; results.len()]),
    };
    let json = report::write(p, refs, &results, &batch, has_table, &used);
    let mut warnings: Vec<&'static str> = results
        .iter()
        .flat_map(|r| r.warnings.iter().copied())
        .collect();
    if area_warning(&batch, p) {
        warnings.push("warn.qc.mass.is_area");
    }
    sort_warnings(&mut warnings);
    Ok(Outcome {
        json,
        table: corrected,
        warnings: warnings.into_iter().map(String::from).collect(),
    })
}

/// The standards over the files: the spread of each area and the files that stand out; their warning is added to the files.
fn batch_of(results: &mut [FileResult], refs: &[RefIon], p: &Params) -> Vec<IstdBatch> {
    let mut ids: Vec<usize> = results
        .iter()
        .flat_map(|r| r.istds.iter().map(|s| s.r))
        .filter(|&r| refs[r].role == Role::Istd)
        .collect();
    crate::sortc::ord(&mut ids);
    ids.dedup();
    let mut out = Vec::new();
    for r in ids {
        let areas: Vec<(usize, f64)> = results
            .iter()
            .enumerate()
            .filter_map(|(k, f)| f.istds.iter().find(|s| s.r == r).map(|s| (k, s.area)))
            .collect();
        let values: Vec<f64> = areas.iter().map(|a| a.1).collect();
        let (rsd, med) = (area_rsd(&values), ols::median(&values));
        if rsd.is_some_and(|x| x > p.warn_is_area_rsd) {
            for &(k, a) in &areas {
                if med > 0.0 && (a / med - 1.0).abs() > p.warn_is_area_rsd {
                    results[k].warnings.push("warn.qc.mass.is_area");
                }
            }
        }
        out.push(IstdBatch {
            name: refs[r].name.clone(),
            n: areas.len(),
            median_area: med,
            rsd,
        });
    }
    for f in results.iter_mut() {
        sort_warnings(&mut f.warnings);
    }
    out
}

/// Whether the batch has a standard whose area varies more than the limit.
pub(crate) fn area_warning(batch: &[IstdBatch], p: &Params) -> bool {
    batch
        .iter()
        .any(|b| b.rsd.is_some_and(|x| x > p.warn_is_area_rsd))
}

/// The `istd` flag of each file of `names` (name, SHA-256) from the samples document (`samples/1`): matched by SHA-256, else by file name (`samples::rows_of`; a file whose row is of another one is `error.badSamples`); no document means every file may hold standards; a document without the file means none.
pub fn istd_flags(samples: Option<&[u8]>, names: &[(String, String)]) -> Result<Vec<bool>> {
    Ok(flags_of(samples, names)?.0)
}

/// `istd_flags`, and the names of the files matched by name against their SHA-256.
fn flags_of<'a>(
    samples: Option<&[u8]>,
    names: &'a [(String, String)],
) -> Result<(Vec<bool>, Vec<&'a str>)> {
    let Some(bytes) = samples else {
        return Ok((vec![true; names.len()], Vec::new()));
    };
    let all = mzlab_core::samples::from_json(bytes)?;
    let (mut flags, mut by_name) = (Vec::with_capacity(names.len()), Vec::new());
    for (k, (name, sha)) in names.iter().enumerate() {
        match crate::samples::rows_of(&all, |c| (&c.file, &c.sha256), names, k) {
            Ok(rows) if rows.iter().all(|c| c.istd == rows[0].istd) => {
                let row = rows.first();
                flags.push(row.is_some_and(|c| c.istd));
                if row.is_some_and(|c| {
                    crate::samples::by_name_only((name, sha), (&c.file, &c.sha256))
                }) {
                    by_name.push(name.as_str());
                }
            }
            _ => return Err(Error::new("error.badSamples").with("file", name.clone())),
        }
    }
    Ok((flags, by_name))
}
