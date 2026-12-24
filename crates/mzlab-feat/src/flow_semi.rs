//! `quant.semi_estimate@1`: a semi-quantitative concentration with an interval for every feature, anchored on the standards the user measured (tier 2 of
//! `docs/studies/SEMIQUANT_STUDY.md`). The response factor `area / concentration` of each standard is modelled in log space against the retention time
//! (a straight line from 5 standards on, the median below); a feature gets `area / factor` and a 90 % prediction interval. No table of other people's
//! data is inside: the model learns only from the standards in the file. The estimate is never written into a calibrated column.
//! Bytes in, text out: `flow run` (`mzlab-cli`) and the browser module `flowtab` (`mzlab-feat-wasm`) call the same function.

use crate::export::sig8;
use crate::sortc::SortC;
use crate::store_read::read_table;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{self, Out};
use std::collections::HashMap;
use std::fmt::Write;

/// The standards file is not a table with the columns `id` and `conc`, or fewer than 2 of its standards have a peak.
pub const ERR_STANDARDS: &str = "err.flow.semi.standards";
/// The parameters are not `{"unit": text}`.
pub const ERR_PARAMS: &str = "err.flow.semi.params";
/// The table has fewer area or state cells than its rows and files need.
pub const ERR_TABLE: &str = "err.flow.semi.table";
/// Warning: standards left out (no peak in the table, or a row that is not in it).
pub const WARN_LEFT_OUT: &str = "warn.flow.semi.leftOut";
/// Warning: fewer than 5 standards, the line against retention time is not fitted and the interval is wide.
pub const WARN_FEW: &str = "warn.flow.semi.few";
/// Warning: features with no peak in any file got no estimate.
pub const WARN_NO_AREA: &str = "warn.flow.semi.noArea";

/// Standards needed to fit a line against the retention time (leave-one-out then still fits one with 4).
const MIN_LINE: usize = 5;
/// Two-sided 90 % quantile of Student's t for 1..=30 degrees of freedom; beyond it `t90` has a series.
const T90: [f64; 30] = [
    6.3138, 2.9200, 2.3534, 2.1318, 2.0150, 1.9432, 1.8946, 1.8595, 1.8331, 1.8125, 1.7959, 1.7823,
    1.7709, 1.7613, 1.7531, 1.7459, 1.7396, 1.7341, 1.7291, 1.7247, 1.7207, 1.7171, 1.7139, 1.7109,
    1.7081, 1.7056, 1.7033, 1.7011, 1.6991, 1.6973,
];

fn t90(df: usize) -> f64 {
    if df == 0 {
        return f64::INFINITY;
    }
    T90.get(df - 1).copied().unwrap_or_else(|| {
        // the first terms of the Cornish-Fisher series around the normal quantile: right to 1e-4 from 31 on
        let (z, d) = (1.644_853_626_951_472_7_f64, df as f64);
        let z3 = z * z * z;
        z + (z3 + z) / (4.0 * d) + (5.0 * z3 * z * z + 16.0 * z3 + 3.0 * z) / (96.0 * d * d)
    })
}

/// The result: the CSV, the model as JSON and the warnings.
pub struct Made {
    pub csv: String,
    pub model: String,
    pub warnings: Vec<&'static str>,
}

/// A standard: its row, retention time and log response factor.
#[derive(Clone, Copy)]
struct Std {
    rt: f64,
    ln_rf: f64,
    conc: f64,
}

/// The fitted model: `ln(area / conc) = a + b * rt`, `b = 0` for the median.
#[derive(Clone, Copy)]
struct Fit {
    a: f64,
    b: f64,
    sigma: f64,
    df: usize,
    n: usize,
    mean_rt: f64,
    sxx: f64,
    line: bool,
}

fn fit(s: &[Std]) -> Fit {
    let n = s.len();
    let nf = n as f64;
    let mean_rt = s.iter().map(|p| p.rt).sum::<f64>() / nf;
    let sxx: f64 = s.iter().map(|p| (p.rt - mean_rt).powi(2)).sum();
    if n >= MIN_LINE && sxx > 0.0 {
        let mean_y = s.iter().map(|p| p.ln_rf).sum::<f64>() / nf;
        let sxy: f64 = s
            .iter()
            .map(|p| (p.rt - mean_rt) * (p.ln_rf - mean_y))
            .sum();
        let b = sxy / sxx;
        let a = mean_y - b * mean_rt;
        let rss: f64 = s.iter().map(|p| (p.ln_rf - a - b * p.rt).powi(2)).sum();
        let df = n - 2;
        return Fit {
            a,
            b,
            sigma: (rss / df as f64).sqrt(),
            df,
            n,
            mean_rt,
            sxx,
            line: true,
        };
    }
    let mut y: Vec<f64> = s.iter().map(|p| p.ln_rf).collect();
    y.sortc_by(f64::total_cmp);
    let a = if n % 2 == 1 {
        y[n / 2]
    } else {
        (y[n / 2 - 1] + y[n / 2]) / 2.0
    };
    let rss: f64 = y.iter().map(|v| (v - a).powi(2)).sum();
    let df = n - 1;
    Fit {
        a,
        b: 0.0,
        sigma: (rss / df as f64).sqrt(),
        df,
        n,
        mean_rt,
        sxx,
        line: false,
    }
}

/// Estimate and half-width (ln units) for an area at a retention time.
fn predict(f: &Fit, area: f64, rt: f64) -> (f64, f64) {
    let h = if f.line {
        1.0 / f.n as f64 + (rt - f.mean_rt).powi(2) / f.sxx
    } else {
        1.0 / f.n as f64
    };
    let hw = t90(f.df) * f.sigma * (1.0 + h).sqrt();
    (libm::exp(libm::log(area) - (f.a + f.b * rt)), hw)
}

/// The standards file: `id` and `conc` columns (a `name` column is ignored), one standard per line, a positive concentration.
fn read_standards(bytes: &[u8]) -> Result<Vec<(u32, f64)>> {
    let bad = || Error::new(ERR_STANDARDS);
    let text = String::from_utf8_lossy(bytes);
    let text = text.trim_start_matches('\u{feff}'); // Excel starts a UTF-8 CSV with it
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    // a quoted field may hold a comma: the ignored `name` column must not shift `id` and `conc`
    let split = |l: &str| -> Vec<String> {
        let (mut out, mut cur, mut quoted) = (Vec::new(), String::new(), false);
        let mut it = l.chars().peekable();
        while let Some(c) = it.next() {
            match c {
                '"' if quoted && it.peek() == Some(&'"') => {
                    cur.push('"');
                    it.next();
                }
                '"' => quoted = !quoted,
                ',' if !quoted => out.push(std::mem::take(&mut cur).trim().to_string()),
                _ => cur.push(c),
            }
        }
        out.push(cur.trim().to_string());
        out
    };
    let head: Vec<String> = split(lines.next().ok_or_else(bad)?)
        .into_iter()
        .map(|h| h.to_lowercase())
        .collect();
    let col = |n: &str| head.iter().position(|h| h == n);
    let (ci, cc) = (col("id").ok_or_else(bad)?, col("conc").ok_or_else(bad)?);
    let mut out = Vec::new();
    for l in lines {
        let c = split(l);
        let id = c
            .get(ci)
            .and_then(|v| v.parse::<u32>().ok())
            .ok_or_else(bad)?;
        let conc = c
            .get(cc)
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|v| v.is_finite() && *v > 0.0)
            .ok_or_else(bad)?;
        out.push((id, conc));
    }
    Ok(out)
}

fn unit_of(params: &str) -> Result<String> {
    if params.trim().is_empty() {
        return Ok("ng/mL".to_string());
    }
    let v = json::parse(params.as_bytes()).map_err(|_| Error::new(ERR_PARAMS))?;
    match v.get("unit") {
        None => Ok("ng/mL".to_string()),
        Some(u) => u
            .str()
            .filter(|s| {
                !s.is_empty() && s.chars().nth(16).is_none() && !s.contains(['\n', '\r', ',', '"'])
            })
            .map(String::from)
            .ok_or_else(|| Error::new(ERR_PARAMS)),
    }
}

/// Leave-one-out over the standards: median fold error and the share of true values inside their interval.
fn leave_one_out(s: &[Std]) -> Option<(usize, f64, f64)> {
    if s.len() < 3 {
        return None;
    }
    let (mut folds, mut inside) = (Vec::new(), 0usize);
    for k in 0..s.len() {
        let rest: Vec<Std> = s
            .iter()
            .enumerate()
            .filter_map(|(i, p)| (i != k).then_some(*p))
            .collect();
        let f = fit(&rest);
        // the area of the held-out standard is conc * exp(ln_rf)
        let area = s[k].conc * libm::exp(s[k].ln_rf);
        let (est, hw) = predict(&f, area, s[k].rt);
        let ratio = est / s[k].conc;
        folds.push(ratio.max(1.0 / ratio));
        if libm::log(ratio).abs() <= hw {
            inside += 1;
        }
    }
    folds.sortc_by(f64::total_cmp);
    let m = folds.len();
    let med = if m % 2 == 1 {
        folds[m / 2]
    } else {
        (folds[m / 2 - 1] + folds[m / 2]) / 2.0
    };
    Some((m, med, inside as f64 / m as f64))
}

/// The mean area of each row over the files that measured it, without overflowing the sum.
pub(crate) fn row_areas(t: &crate::aligned::Aligned) -> Vec<Option<f64>> {
    (0..t.len())
        .map(|r| {
            let v: Vec<f64> = (0..t.n_files)
                .filter_map(|k| crate::norm::measured(t, r, k))
                .collect();
            let n = v.len() as f64;
            (!v.is_empty()).then(|| v.iter().map(|a| a / n).sum::<f64>())
        })
        .collect()
}

/// The CSV of the estimates and the number of rows that had no peak.
fn rows_csv(
    t: &crate::aligned::Aligned,
    areas: &[Option<f64>],
    std_ids: &[u32],
    f: &Fit,
    (rt_lo, rt_hi): (f64, f64),
    unit: &str,
) -> (String, usize) {
    let model = if f.line { "rt-line" } else { "median" };
    let mut csv = String::from("id,mz,rt_min,area,conc_estimate,conc_estimate_low,conc_estimate_high,conc_estimate_factor,conc_estimate_model,conc_estimate_domain,conc_estimate_unit\n");
    let mut no_area = 0usize;
    for (r, area) in areas.iter().enumerate() {
        let id = t.id(r);
        let head = format!(
            "{},{},{},{}",
            id,
            crate::export::fix(t.mz[r], 5),
            crate::export::fix(t.rt[r], 4),
            area.map_or(String::new(), sig8)
        );
        if std_ids.contains(&id) {
            let _ = writeln!(csv, "{head},,,,,standard,,{unit}");
        } else if let Some(a) = *area {
            let (est, hw) = predict(f, a, t.rt[r]);
            let domain = if (rt_lo..=rt_hi).contains(&t.rt[r]) {
                "inside"
            } else {
                "outside"
            };
            let _ = writeln!(
                csv,
                "{head},{},{},{},{},{model},{domain},{unit}",
                sig8(est),
                sig8(est / libm::exp(hw)),
                sig8(est * libm::exp(hw)),
                sig8(libm::exp(hw))
            );
        } else {
            no_area += 1;
            let _ = writeln!(csv, "{head},,,,,,,{unit}");
        }
    }
    (csv, no_area)
}

/// `semiquant/1`: the model, its spread and the leave-one-out check.
fn model_json(f: &Fit, unit: &str, (rt_lo, rt_hi): (f64, f64), std: &[Std]) -> String {
    let model = if f.line { "rt-line" } else { "median" };
    let mut o = Out::default();
    o.raw("{\"schema\":\"semiquant/1\",\"tier\":2,\"model\":")
        .str(model);
    o.raw(",\"unit\":").str(unit);
    o.raw(",\"standards\":").int(f.n as i64);
    o.raw(",\"intercept\":").num(f.a);
    o.raw(",\"slope_per_min\":").num(f.b);
    o.raw(",\"sigma\":").num(f.sigma);
    o.raw(",\"df\":").int(f.df as i64);
    o.raw(",\"level\":0.9,\"rt_min\":").num(rt_lo);
    o.raw(",\"rt_max\":").num(rt_hi);
    match leave_one_out(std) {
        Some((n, med, cov)) => {
            o.raw(",\"leave_one_out\":{\"n\":").int(n as i64);
            o.raw(",\"median_fold_error\":").num(med);
            o.raw(",\"coverage\":").num(cov);
            o.raw("}");
        }
        None => {
            o.raw(",\"leave_one_out\":null");
        }
    }
    o.raw("}");
    o.0
}

/// The estimates for `table` (the bytes of a `.mzfeat`) from `standards` (CSV `id,conc`: the row of the table that is the standard and its concentration).
/// `params` is empty or `{"unit": text}`, only a label for the output.
pub fn estimate(table: &[u8], standards: &[u8], params: &str) -> Result<Made> {
    let unit = unit_of(params)?;
    let listed = read_standards(standards)?;
    let (t, _) = read_table(table)?;
    let cells = t.len().checked_mul(t.n_files);
    if cells != Some(t.area.len()) || cells != Some(t.state.len()) || t.rt.len() != t.len() {
        return Err(Error::new(ERR_TABLE));
    }
    let areas = row_areas(&t);
    let row_of: HashMap<u32, usize> = (0..t.len()).map(|r| (t.id(r), r)).collect();
    let (mut std, mut std_ids, mut left_out) = (Vec::new(), Vec::new(), 0usize);
    for (id, conc) in &listed {
        match row_of.get(id).and_then(|&r| areas[r].map(|a| (r, a))) {
            Some((r, a)) if !std_ids.contains(id) => {
                std.push(Std {
                    rt: t.rt[r],
                    ln_rf: libm::log(a) - libm::log(*conc),
                    conc: *conc,
                });
                std_ids.push(*id);
            }
            _ => left_out += 1,
        }
    }
    if std.len() < 2 {
        return Err(Error::new(ERR_STANDARDS));
    }
    let f = fit(&std);
    let (rt_lo, rt_hi) = std.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| {
        (lo.min(p.rt), hi.max(p.rt))
    });
    let (csv, no_area) = rows_csv(&t, &areas, &std_ids, &f, (rt_lo, rt_hi), &unit);
    let model_text = model_json(&f, &unit, (rt_lo, rt_hi), &std);
    let mut warnings = Vec::new();
    if left_out > 0 {
        warnings.push(WARN_LEFT_OUT);
    }
    if f.n < MIN_LINE {
        warnings.push(WARN_FEW);
    }
    if no_area > 0 {
        warnings.push(WARN_NO_AREA);
    }
    Ok(Made {
        csv,
        model: model_text,
        warnings,
    })
}

/// The result as one JSON text for the page: `{"csv","model","warnings"}`.
pub fn estimate_json(table: &[u8], standards: &[u8], params: &str) -> Result<String> {
    let m = estimate(table, standards, params)?;
    let mut o = Out::default();
    o.raw("{\"csv\":").str(&m.csv);
    o.raw(",\"model\":").str(&m.model);
    o.raw(",\"warnings\":[");
    for (k, w) in m.warnings.iter().enumerate() {
        o.raw(if k > 0 { "," } else { "" }).str(w);
    }
    o.raw("]}");
    Ok(o.0)
}

#[cfg(test)]
#[path = "flow_semi_tests.rs"]
mod tests;
