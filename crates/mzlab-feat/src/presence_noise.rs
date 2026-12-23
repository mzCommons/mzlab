//! Presence judged against the noise (`row-noise/1`). Without a blank, a feature is absent at time 0 when it is not above the noise of its own RT window in the
//! time-0 file. Here the noise area of every row is measured on the `.mzidx` of the time-0 files (`ionstat::measure` on the XIC of the row, window apart);
//! `table.compare` and `table.kinetic_class` take the text as the parameter `row_noise`, so site, app and CLI judge the same numbers.

use crate::flow_compare::{number, param, reference_of, Reference};
use crate::flow_kinetic_class_cells::columns;
use crate::sortc;
use crate::sweep::{ppm_ranges, windows};
use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_core::ionstat::{measure, FloorAsk, FloorParams};
use mzlab_core::json::{parse, Value};
use mzlab_core::jsonb::{num, text, write, Obj};

pub const SCHEMA: &str = "row-noise/1";
/// Half width of the RT window of a row (minutes): the `rt_tol` of the gap fill, so the window is 12 s.
pub const HALF_WINDOW_MIN: f64 = 0.1;
/// The area of the noise of the window is this many times the noise of the file times the width of the window.
pub const NOISE_FACTOR: f64 = 3.0;
/// m/z window of the XIC of a row: ppm at high resolution, Da at unit resolution.
const PPM: f64 = 5.0;
const DA: f64 = 0.3;
const SLAB_PEAKS: usize = 250_000;

/// Which step asks: the reference columns are the ones `table.compare` selects, or the columns with the role `t0`.
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Compare,
    KineticClass,
}

/// `pseudocount_rule`: `auto` (noise only without a blank and with indexes), `noise` (always) or `median` (the time-0 median rule).
fn rule_of(params: &[(String, Value)]) -> Result<&str> {
    match param(params, "pseudocount_rule").and_then(Value::str) {
        None | Some("auto") => Ok("auto"),
        Some("noise") => Ok("noise"),
        Some("median") => Ok("median"),
        Some(_) => Err(Error::new("err.compare.param")
            .with("detail", "pseudocount_rule must be auto, noise or median")),
    }
}

/// The noise areas the call carries (`row_noise`, a `row-noise/1` text): one per row, NaN where a row was not measured, and the sentence that says how.
pub fn from_params(params: &[(String, Value)]) -> Result<Option<(Vec<f64>, String)>> {
    let Some(t) = param(params, "row_noise").and_then(Value::str) else {
        return Ok(None);
    };
    let bad =
        || Error::new("err.compare.param").with("detail", "row_noise is not a row-noise/1 text");
    let v = parse(t.as_bytes()).map_err(|_| bad())?;
    let areas = v
        .get("noise_area")
        .map(Value::arr)
        .ok_or_else(bad)?
        .iter()
        .map(|x| x.f64().unwrap_or(f64::NAN))
        .collect();
    let note = v
        .get("note")
        .and_then(Value::str)
        .ok_or_else(bad)?
        .to_string();
    Ok(Some((areas, note)))
}

fn stem(name: &str) -> String {
    let base = name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(name)
        .to_lowercase();
    let mut s = base.as_str();
    while let Some(h) = [".mzidx", ".mzml", ".cen"]
        .iter()
        .find_map(|e| s.strip_suffix(e))
    {
        s = h;
    }
    // the index step names its files `idx-<file>.mzidx`
    s.strip_prefix("idx-").unwrap_or(s).to_string()
}

/// The noise area of the window of every row (NaN where the file has no scan to measure): `rows` are (m/z, RT in minutes).
fn file_noise<R: ReadAt>(index: &mut Index<R>, rows: &[(f64, f64)]) -> Result<Vec<f64>> {
    let mut out = vec![f64::NAN; rows.len()];
    let Some(si) = index.survey_of(None) else {
        return Ok(out);
    };
    let rt = index.arrays(si)?.rt.clone();
    if rt.len() < 3 {
        return Ok(out);
    }
    let tol = if index.hr1() { PPM } else { -DA };
    let mut order: Vec<usize> = (0..rows.len()).collect();
    sortc::any_by(&mut order, |&a, &b| {
        rows[a].0.total_cmp(&rows[b].0).then(a.cmp(&b))
    });
    let ranges = ppm_ranges(&order.iter().map(|&i| rows[i].0).collect::<Vec<_>>(), tol);
    let mut y = vec![0.0f64; rt.len()];
    windows(index, si, &ranges, SLAB_PEAKS, |q, a, b, slab| {
        y.iter_mut().for_each(|v| *v = 0.0);
        slab.add_trace(a, b, 0, &mut y)?;
        let r = order[q];
        let c = rows[r].1;
        let ask = FloorAsk {
            from: None,
            to: None,
            peak: Some((c - HALF_WINDOW_MIN, c + HALF_WINDOW_MIN)),
        };
        if let Ok(m) = measure(&rt, &y, ask, FloorParams::default()) {
            out[r] = NOISE_FACTOR * m.floor.noise * 2.0 * HALF_WINDOW_MIN * 60.0;
        }
        Ok(())
    })?;
    Ok(out)
}

fn median(mut v: Vec<f64>) -> f64 {
    sortc::by(&mut v, f64::total_cmp);
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    }
}

/// The reference columns of the table and whether it has a blank, for `kind`.
fn reference(
    kind: Kind,
    params: &[(String, Value)],
    name: &str,
    table: &[u8],
    samples: Option<&[u8]>,
) -> Result<Reference> {
    if kind == Kind::Compare {
        return reference_of(params, name, table, samples);
    }
    let q = param(params, "quantity")
        .and_then(Value::str)
        .unwrap_or("area");
    let l = crate::flow_compare::load(table, name, q, None)?;
    let cols = columns(&l, samples)?;
    let of = |role: &str| {
        (0..cols.len())
            .filter(|&i| cols[i].role == role)
            .collect::<Vec<_>>()
    };
    let rows = l.mz.iter().copied().zip(l.rt.iter().copied()).collect();
    Ok((
        rows,
        of("t0").iter().map(|&i| l.names[i].clone()).collect(),
        !of("blank").is_empty(),
    ))
}

/// The `row-noise/1` text for the reference files of the table, or `None` when the rule of the call is not the noise: a given pseudocount wins, `median` asks for the
/// time-0 median, and `auto` takes the noise only without a blank and with indexes. `names[k]` is the name of the file whose `.mzidx` `open(k)` gives.
pub fn row_noise_text(
    kind: Kind,
    params: &[(String, Value)],
    name: &str,
    table: &[u8],
    samples: Option<&[u8]>,
    names: &[String],
    open: &mut dyn FnMut(usize) -> Result<(Box<dyn ReadAt>, u64)>,
) -> Result<Option<String>> {
    let rule = rule_of(params)?;
    if number(params, "pseudocount").is_some() || rule == "median" {
        return Ok(None);
    }
    let (rows, refs, has_blank) = reference(kind, params, name, table, samples)?;
    if rule == "auto" && (has_blank || names.is_empty()) {
        return Ok(None);
    }
    let have: Vec<String> = names.iter().map(|n| stem(n)).collect();
    let used: Vec<(usize, &String)> = refs
        .iter()
        .filter_map(|r| have.iter().position(|h| *h == stem(r)).map(|k| (k, r)))
        .collect();
    if used.is_empty() && rule == "auto" {
        // the indexes of every file may be wired: those of no time-0 file leave the rule of the time-0 median, which `choices` says
        return Ok(None);
    }
    if used.is_empty() {
        return Err(Error::new("err.compare.noiseIndex").with(
            "detail",
            format!(
                "no .mzidx for the time-0 files ({}); give the index of each with --index",
                refs.join(", ")
            ),
        ));
    }
    let mut per_file: Vec<Vec<f64>> = Vec::with_capacity(used.len());
    for (k, _) in &used {
        let (r, size) = open(*k)?;
        let mut index = Index::open(r, size)?;
        per_file.push(file_noise(&mut index, &rows)?);
    }
    let areas: Vec<f64> = (0..rows.len())
        .map(|i| {
            let v: Vec<f64> = per_file
                .iter()
                .map(|f| f[i])
                .filter(|x| x.is_finite())
                .collect();
            if v.is_empty() {
                f64::NAN
            } else {
                median(v)
            }
        })
        .collect();
    let files: Vec<&str> = used.iter().map(|(_, r)| r.as_str()).collect();
    let note = format!(
        "time-0 file{} {}; window of the row {} min on each side of its RT, {} x the noise of the file x the window in seconds, m/z window {}",
        if files.len() == 1 { "" } else { "s" },
        files.join(", "),
        HALF_WINDOW_MIN,
        NOISE_FACTOR,
        "5 ppm at high resolution, 0.3 Da at unit resolution"
    );
    let nan_null = |v: f64| if v.is_finite() { num(v) } else { Value::Null };
    Ok(Some(write(
        &Obj::new()
            .put("schema", text(SCHEMA))
            .put("files", Value::Arr(files.iter().map(|f| text(f)).collect()))
            .n("half_window_min", HALF_WINDOW_MIN)
            .n("noise_factor", NOISE_FACTOR)
            .put("note", text(&note))
            .put(
                "noise_area",
                Value::Arr(areas.iter().map(|&v| nan_null(v)).collect()),
            )
            .done(),
    )))
}
