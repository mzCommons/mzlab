//! The peak table the program that wrote an ANDI-Chromatography file left in it (ASTM E1947, the `peak_*` and `baseline_*` variables of `peak_number`), as the
//! `vendor_peaks` section of `method/1`: the vendor's own numbers, apart from mzLab's integration. A value the file does not give is absent.

use mzlab_core::idxread::ReadAt;
use mzlab_core::method::{obj, text, V};
use mzlab_core::readers::Limits;

use super::chromato::{per_minute, text as file_text};
use super::ms::counts::is_fill;
use super::netcdf::{scale, Cdf, Kind};

/// The most rows kept; `rows_total` says how many the file lists.
const ROWS_MAX: u64 = 5000;

/// The variables that are retention times (in `retention_unit`), and their keys.
const TIMES: [(&str, &str); 6] = [
    ("peak_retention_time", "rt_min"),
    ("peak_start_time", "start_min"),
    ("peak_end_time", "end_min"),
    ("peak_width", "width_min"),
    ("baseline_start_time", "baseline_start_min"),
    ("baseline_stop_time", "baseline_stop_min"),
];
/// The other numbers, as the file has them.
const NUMBERS: [(&str, &str); 10] = [
    ("peak_amount", "amount"),
    ("peak_area", "area"),
    ("peak_area_percent", "area_percent"),
    ("peak_height", "height"),
    ("peak_height_percent", "height_percent"),
    ("baseline_start_value", "baseline_start_value"),
    ("baseline_stop_value", "baseline_stop_value"),
    ("retention_index", "retention_index"),
    ("peak_asymmetry", "asymmetry"),
    ("peak_efficiency", "efficiency"),
];
const TEXTS: [(&str, &str); 4] = [
    ("peak_name", "name"),
    ("peak_amount_unit", "amount_unit"),
    ("peak_start_detection_code", "start_code"),
    ("peak_stop_detection_code", "stop_code"),
];

/// The table and what went wrong with it.
#[derive(Default)]
pub(super) struct Peaks {
    pub(super) table: Option<V>,
    pub(super) warnings: Vec<V>,
}

fn warning(key: &str, place: &str) -> Option<V> {
    obj(vec![("key", text(key)), ("place", text(place))])
}

/// The text columns: names, units and detection codes.
fn texts(
    cdf: &Cdf,
    data: &mut dyn ReadAt,
    limits: &Limits,
    rows: &mut [Vec<(&'static str, V)>],
    cut: &mut bool,
    bad: &mut Vec<&'static str>,
) {
    let total = cdf
        .find("peak_retention_time")
        .map_or(0, |v| cdf.elements(v));
    for (name, key) in TEXTS {
        let Some(v) = cdf.find(name) else { continue };
        if v.tipo != Kind::Char {
            bad.push(name);
            continue;
        }
        if cdf.held(v) < cdf.elements(v) {
            *cut = true;
            continue;
        }
        match cdf.strings(data, limits, v) {
            Ok(s) if s.len() as u64 == total => {
                for (row, s) in rows.iter_mut().zip(s) {
                    if let Some(s) = text(&s) {
                        row.push((key, s));
                    }
                }
            }
            _ => bad.push(name),
        }
    }
}

pub(super) fn read(cdf: &Cdf, data: &mut dyn ReadAt, limits: &Limits) -> Peaks {
    let mut out = Peaks::default();
    let Some(rt) = cdf.find("peak_retention_time") else {
        return out;
    };
    let total = cdf.elements(rt);
    let n = total.min(ROWS_MAX);
    let mut rows: Vec<Vec<(&'static str, V)>> = (0..n).map(|_| Vec::new()).collect();
    let (mut cut, mut bad) = (total > n, Vec::new());
    let per_minute = per_minute(cdf);
    let numbers = TIMES.map(|(v, k)| (v, k, per_minute));
    let numbers = numbers
        .into_iter()
        .chain(NUMBERS.map(|(v, k)| (v, k, 1.0)))
        .chain([("manually_reintegrated_peaks", "manually_reintegrated", 1.0)]);
    for (name, key, per) in numbers {
        let Some(v) = cdf.find(name) else { continue };
        if v.tipo == Kind::Char || cdf.elements(v) != total {
            bad.push(name);
            continue;
        }
        // only what lies in the file: a cut column has no values past its end
        let held = cdf.held(v).min(n);
        cut |= held < n;
        let Ok(mut x) = cdf.read(data, limits, v, 0, held) else {
            bad.push(name);
            continue;
        };
        x.iter_mut()
            .filter(|y| is_fill(v, **y))
            .for_each(|y| *y = f64::NAN);
        scale(&mut x, v);
        for (row, y) in rows.iter_mut().zip(x) {
            if y.is_finite() && y != -9999.0 {
                row.push((key, V::Num(y / per)));
            }
        }
    }
    texts(cdf, data, limits, &mut rows, &mut cut, &mut bad);
    rows.retain(|r| !r.is_empty());
    let found = !rows.is_empty();
    out.table = obj(vec![
        ("rows", Some(V::Arr(rows.into_iter().map(V::Obj).collect()))),
        ("rows_total", found.then_some(V::Num(total as f64))),
        (
            "name",
            file_text(cdf, data, limits, "peak_processing_results_table_name")
                .filter(|_| found)
                .and_then(|t| text(&t)),
        ),
        (
            "amount_unit",
            file_text(cdf, data, limits, "peak_amount_unit")
                .filter(|_| found && cdf.find("peak_amount_unit").is_none())
                .and_then(|t| text(&t)),
        ),
    ]);
    if cut {
        out.warnings
            .extend(warning("meta.truncated", "vendor_peaks"));
    }
    for name in bad {
        out.warnings
            .extend(warning("meta.notDecoded", &format!("vendor_peaks.{name}")));
    }
    out
}
