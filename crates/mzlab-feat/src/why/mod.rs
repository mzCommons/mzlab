//! `why-missing/1`: why an ion the user expects is not in the results of a run. It reads what the run kept and nothing else: the table, the index and
//! the detection of each file, the estimates (noise floor, minimum height, when the detection does not say what it ran with), `flt.json` and the hypotheses of the products. Nothing runs again and no row
//! changes. The answer names the first step where the signal stops (`Verdict::case`), with the number that decided it and its limit. What the run did
//! not keep is never guessed: the case is `undecided` and `missing` names the files.
//!
//! Order: a row of the table (`rows`: another ion group, a filter, not a product), else a peak of the detection (`probe`: not aligned), else the
//! index (no signal, below the floor, not a peak).

mod files;
mod probe;
mod rows;
mod say;

pub use files::Files;
pub use probe::{peaks_in, signal_in, used_in};

use mzlab_core::elements::{ion_mz, mass, parse_formula};
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, Value};

use crate::aligned::Aligned;
use crate::axis::half;
use crate::samples::Sample;

pub const SCHEMA: &str = "why-missing/1";
/// The tolerance when the request has none, ppm (the one of the mass search of the table).
pub const DEFAULT_PPM: f64 = 5.0;

/// The tolerance at unit resolution when the request has none, Da (the one of the mass search of the page).
pub const DEFAULT_DA: f64 = 0.5;

/// What the user looks for: an ion, within `ppm` (or `da`, at unit resolution) and, when given, 0.1 min of `rt`.
#[derive(Debug, Clone, Copy)]
pub struct Query {
    pub mz: f64,
    pub ppm: f64,
    pub da: Option<f64>,
    pub rt: Option<f64>,
}

impl Query {
    pub(crate) fn tol(&self) -> f64 {
        self.da.unwrap_or_else(|| half(self.mz, self.ppm))
    }
}

/// What the detection of a file ran with: the values of the user, of the preset or of the estimates, whichever won.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Used {
    pub floor: f64,
    pub min_height: f64,
    /// The m/z was read in Da (unit resolution).
    pub unit: bool,
}

/// The strongest point of the trace of an ion in a file, in counts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Signal {
    pub height: f64,
    pub rt: f64,
}

/// A peak of the detection of a file.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Peak {
    pub mz: f64,
    pub rt: f64,
    pub height: f64,
    /// A side lobe of a much stronger ion (Fourier transform): alignment leaves it out.
    pub lobe: bool,
}

/// The files of a run, one question per file. `None` is "the run did not keep this file": the answer is then `undecided` for that step.
pub trait Kept {
    /// The strongest point of the trace within `tol` Da of `mz` (and in `rt`, minutes, when given), in the polarity `pol` (0: any).
    fn signal(
        &mut self,
        file: usize,
        mz: f64,
        tol: f64,
        rt: Option<(f64, f64)>,
        pol: i8,
    ) -> Result<Option<Signal>>;
    /// The peaks of the detection with m/z in `[lo, hi]`.
    fn peaks(&mut self, file: usize, lo: f64, hi: f64) -> Result<Option<Vec<Peak>>>;
    /// What the detection ran with; `None` when its file is not kept or does not say.
    fn used(&mut self, _file: usize) -> Result<Option<Used>> {
        Ok(None)
    }
}

/// The small documents of a run: `estimates/1` per file (same order as the samples), `flt.json`, `tpv.json` and the `hypotheses/3` of the products.
#[derive(Default)]
pub struct Docs {
    pub estimates: Vec<Option<Value>>,
    pub filter: Option<Value>,
    /// `tpv.json`: the same filter on the table of the products (`tp.link`), which numbers its rows again.
    pub filter_products: Option<Value>,
    pub hypotheses: Option<Value>,
    /// The ion of the molecule of the run (`parent.json`), when the plan searches the products of one: it is searched too.
    pub parent_mz: Option<f64>,
}

/// The answer: the case, the sentence and the numbers behind it.
#[derive(Debug, Clone, Default)]
pub struct Verdict {
    /// `no_signal`, `below_floor`, `not_a_peak`, `not_aligned`, `other_group`, `filtered`, `not_candidate`, `present`, `undecided`.
    pub case: &'static str,
    pub message: String,
    pub row: Option<u32>,
    pub group_row: Option<u32>,
    pub file: Option<String>,
    pub value: Option<f64>,
    pub limit: Option<f64>,
    /// The step and the parameter of the plan that decided, when there is one (`flt`, `blank_ratio`).
    pub setting: Option<(&'static str, &'static str)>,
    /// What the run did not keep and the answer needed: `index`, `detections`.
    pub missing: Vec<&'static str>,
}

fn bad(detail: &str) -> Error {
    Error::new("err.why.request").with("detail", detail)
}

fn doc(v: &Value, key: &str) -> Result<Option<Value>> {
    match v.get(key).and_then(Value::str) {
        Some(t) if !t.is_empty() => parse(t.as_bytes()).map(Some),
        _ => Ok(None),
    }
}

/// The ion of a request: `mz`, or `formula` with its `adduct`. With no tolerance it is 0.5 Da when the run read the m/z in Da (`unit`), else 5 ppm.
fn query_of(v: &Value, unit: impl FnOnce() -> Result<bool>) -> Result<Query> {
    let num = |k: &str| v.get(k).and_then(Value::f64).filter(|x| x.is_finite());
    let mz = match (num("mz"), v.get("formula").and_then(Value::str)) {
        (Some(mz), _) => mz,
        (None, Some(f)) => {
            let adduct = v.get("adduct").and_then(Value::str).unwrap_or("[M+H]+");
            let m = mass(&parse_formula(f)?);
            ion_mz(m, adduct).ok_or_else(|| bad("the adduct is not in the table"))?
        }
        _ => return Err(bad("give mz, or formula and adduct")),
    };
    let (ppm, da) = match (num("da"), num("ppm")) {
        (Some(da), _) => (da / mz * 1e6, Some(da)),
        (None, Some(ppm)) => (ppm, None),
        (None, None) if unit()? => (DEFAULT_DA / mz * 1e6, Some(DEFAULT_DA)),
        _ => (DEFAULT_PPM, None),
    };
    if mz <= 0.0 || ppm <= 0.0 || num("rt").is_some_and(|r| r < 0.0) {
        return Err(bad("mz and ppm are positive, rt is not negative"));
    }
    Ok(Query {
        mz,
        ppm,
        da,
        rt: num("rt"),
    })
}

/// The ion of `parent.json` (`{formula, adduct}`): with no adduct [M-H]- when the hypotheses were made in negative mode, else [M+H]+.
fn parent_ion(parent: Option<&Value>, hyp: Option<&Value>) -> Result<Option<f64>> {
    let Some(parent) = parent else {
        return Ok(None);
    };
    let written = crate::parent_formula::written_adduct(parent)?;
    let Some(formula) = parent.get("formula").and_then(Value::str) else {
        return Ok(None);
    };
    let neg = hyp
        .and_then(|h| h.get("polarity"))
        .and_then(Value::f64)
        .is_some_and(|p| p < 0.0);
    let adduct = written
        .as_deref()
        .unwrap_or(if neg { "[M-H]-" } else { "[M+H]+" });
    let neutral = parse_formula(formula).ok();
    Ok(neutral.and_then(|f| ion_mz(mass(&f), adduct)))
}

fn docs_of(v: &Value, n_files: usize) -> Result<Docs> {
    let mut d = Docs::default();
    for k in 0..n_files {
        let text = v
            .get("estimates")
            .and_then(|a| a.arr().get(k))
            .and_then(Value::str)
            .filter(|t| !t.is_empty());
        d.estimates
            .push(text.map(|t| parse(t.as_bytes())).transpose()?);
    }
    d.filter = doc(v, "filter")?;
    d.filter_products = doc(v, "filter_products")?;
    d.hypotheses = doc(v, "hypotheses")?;
    d.parent_mz = parent_ion(doc(v, "parent")?.as_ref(), d.hypotheses.as_ref())?;
    Ok(d)
}

/// `route` over a `.mzfeat` read by offsets and the `samples/1` text, put in the order of the files of the table: the one call of the browser, the app and the CLI.
pub fn route_table<R: mzlab_core::idxread::ReadAt>(
    r: &mut R,
    size: u64,
    samples_json: &str,
    request: &str,
    kept: &mut dyn Kept,
) -> Result<String> {
    let (t, meta) = crate::store::read_table_from(r, size)?;
    let text = mzlab_core::samples::order_like(samples_json, &crate::store::input_names(&meta))?;
    let s = crate::samples::from_json(text.as_bytes())?;
    if s.len() != t.n_files {
        return Err(Error::new("error.badView"));
    }
    route(&t, &s, request, kept)
}

/// The `why-missing/1` of a request `{mz | formula, adduct, ppm | da, rt, estimates: [text|null], filter, filter_products, hypotheses, parent: text|null}`.
pub fn route(
    t: &Aligned,
    samples: &[Sample],
    request: &str,
    kept: &mut dyn Kept,
) -> Result<String> {
    let v = parse(request.as_bytes())?;
    let q = query_of(&v, || {
        if !t.q3.is_empty() {
            return Ok(true);
        }
        for k in 0..t.n_files {
            if let Some(u) = kept.used(k)? {
                return Ok(u.unit);
            }
        }
        Ok(false)
    })?;
    let docs = docs_of(&v, t.n_files)?;
    let verdict = explain(t, samples, &q, &docs, kept)?;
    Ok(say::json(&q, samples.len(), &docs, &verdict))
}

/// The verdict for an ion.
pub fn explain(
    t: &Aligned,
    samples: &[Sample],
    q: &Query,
    docs: &Docs,
    kept: &mut dyn Kept,
) -> Result<Verdict> {
    let found = rows::find(t, q);
    if !found.is_empty() {
        return Ok(rows::judge(t, samples, q, docs, &found));
    }
    let mut v = probe::judge(t, samples, q, docs, kept)?;
    say::plan_note(&mut v, docs, q);
    Ok(v)
}
