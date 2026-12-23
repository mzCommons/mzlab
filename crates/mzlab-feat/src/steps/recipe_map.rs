//! The one mapping between the parameters of the feature descriptors (`features.detect`, `features.align`, `features.gapfill`, `features.ms2_link`) and
//! the fields of `Recipe`: `apply` writes values onto a recipe, `values` reads them back. Used by the native runner of plans (`mzlab-cli`) and by
//! `tests/steps.rs`.

use mzlab_core::error::{Error, Result};
use mzlab_core::json::Value;

use crate::adap_peak::AdapPeak;
use crate::axis::{da, MassAxis};
use crate::centwave::{CentWave, Peak};
use crate::lrnoise::set_gate;
use crate::recipe::{Mode, Recipe};

use super::recipe_algo;
use super::recipe_iso;

/// `err.flow.param.type` of parameter `name` of `step`, with the value it was given.
fn bad(step: &str, name: &str, v: &Value) -> Error {
    Error::new("err.flow.param.type")
        .with("instance", step)
        .with("param", name)
        .with("detail", mzlab_core::flow::value_text(v))
}

/// `area_from` of `features.detect` (`channel`; `window`, the sum of the quality trace; `xic`, its trapezoid on the real retention times) and
/// `stitch` (`strict` or `wide`): a value other than the first turns its switch on.
fn set_trace_choice(r: &mut Recipe, step: &str, k: &str, v: &Value) -> Result<()> {
    if k == "area_from" {
        let q = &mut r.steps.quality;
        (q.area_window, q.area_xic) = match v.str() {
            Some("channel") => (false, false),
            Some("window") => (true, false),
            Some("xic") => (false, true),
            _ => return Err(bad(step, k, v)),
        };
        r.fill.xic = q.area_xic;
        return Ok(());
    }
    let (flag, on) = (&mut r.detect.stitch_wide, ["strict", "wide"]);
    *flag = match v.str() {
        Some(x) if x == on[0] => false,
        Some(x) if x == on[1] => true,
        _ => return Err(bad(step, k, v)),
    };
    Ok(())
}

/// `area_base` of `features.detect`: `foot`, from the base of each peak; `zero`, down to zero. The detected rows and the filled cells take the same.
fn set_area_base(r: &mut Recipe, step: &str, k: &str, v: &Value) -> Result<()> {
    let foot = match v.str() {
        Some("foot") => true,
        Some("zero") => false,
        _ => return Err(bad(step, k, v)),
    };
    r.steps.quality.area_foot = foot;
    r.fill.foot = foot;
    Ok(())
}

fn area_from(q: &crate::quality::QParams) -> &'static str {
    match (q.area_window, q.area_xic) {
        (_, true) => "xic",
        (true, _) => "window",
        _ => "channel",
    }
}

fn choice(on: bool, yes: &str, no: &str) -> Value {
    Value::Str(if on { yes } else { no }.into())
}

/// A tolerance written on the wrong axis: `param` is in ppm on the unit axis or `tol_da`/`dup_da` on the ppm axis; never read as the other unit.
fn wrong_axis(r: &Recipe, param: &str) -> Error {
    let axis = if r.detect.axis.is_da() { "Da" } else { "ppm" };
    Error::new("err.flow.param.axis")
        .with("param", param)
        .with("axis", axis)
}

/// The m/z tolerances are in ppm on the ppm axis only and `tol_da` on the unit axis only; the other unit is `err.flow.param.axis`.
fn axis_gate(r: &Recipe, step: &str, k: &str) -> Result<()> {
    let ppm_only = matches!(
        (step, k),
        ("features.align", "ppm" | "max_ppm_span")
            | ("features.gapfill", "ppm")
            | ("features.detect", "mz_tol")
            | ("features.ms2_link", "tol_ppm")
    );
    let wrong = if k == "tol_da" {
        !r.detect.axis.is_da()
    } else {
        ppm_only && r.detect.axis.is_da()
    };
    if wrong {
        return Err(wrong_axis(r, k));
    }
    Ok(())
}

/// `tol_da` of `step` onto the recipe (a tolerance in Da is minus its value, `axis::da`).
fn set_tol_da(r: &mut Recipe, step: &str, x: f64) {
    match step {
        "features.align" => {
            r.align.ion.ppm = da(x);
            r.align.ion.max_ppm_span = da(2.0 * x);
        }
        "features.gapfill" => r.fill.ppm = da(x),
        _ => r.steps.ms2.tol_ppm = da(x),
    }
}

/// Writes `params` (descriptor names, any order; `algorithm`, `axis` and `isotopes` are applied before the rest; `algorithm` is `centwave`, `masstrace` or `adap_localmin` for `features.detect`, `groups` or `join` for `features.align`, `integrate` or `peak_finder` for `features.gapfill`) of `step` onto `r`. An unknown name is `err.flow.param.unknown`.
pub fn apply(r: &mut Recipe, step: &str, params: &[(String, Value)]) -> Result<()> {
    let mut sorted: Vec<&(String, Value)> = params.iter().collect();
    mzlab_core::sortc::slice_by_key(&mut sorted, |(k, _)| {
        !matches!(k.as_str(), "algorithm" | "axis" | "isotopes")
    });
    for (k, v) in sorted {
        set(r, step, k, v)?;
    }
    Ok(())
}

/// Detect parameters that belong to the peak model: the algorithm, those of the wavelet model and those of `adap_localmin`.
const PEAK_KEYS: [&str; 13] = [
    "algorithm",
    "ppm",
    "peak_width_s",
    "width_s",
    "snr",
    "broad_peaks",
    "noise_factor",
    "abs_da",
    "smooth_window",
    "chrom_threshold",
    "search_rt",
    "min_ratio",
    "duration",
];

/// `[min, max]` minutes (`Some(None)` for null = all rows); `None` when the value is not a range.
fn rt_range(v: &Value) -> Option<Option<(f64, f64)>> {
    if matches!(v, Value::Null) {
        return Some(None);
    }
    pair(v).map(Some)
}

fn set_peak(r: &mut Recipe, step: &str, k: &str, v: &Value) -> Result<()> {
    if k == "algorithm" {
        r.detect.peak = match v.str() {
            Some("centwave") => Peak::CentWave(CentWave::default()),
            Some("masstrace") => Peak::Minima,
            Some("adap_localmin") => Peak::Adap(AdapPeak::default()),
            _ => return Err(bad(step, k, v)),
        };
        return Ok(());
    }
    if let Peak::Adap(a) = &mut r.detect.peak {
        return set_adap(a, step, k, v);
    }
    let Peak::CentWave(c) = &mut r.detect.peak else {
        return Err(unknown(step, k));
    };
    if k == "broad_peaks" {
        c.broad.enabled = v.bool().ok_or_else(|| bad(step, k, v))?;
        return Ok(());
    }
    let num = v.f64().ok_or_else(|| bad(step, k, v));
    match k {
        "ppm" => c.ppm = num?,
        "snr" => c.snr = num?,
        "peak_width_s" | "width_s" => {
            match (v.at(0).and_then(Value::f64), v.at(1).and_then(Value::f64)) {
                (Some(a), Some(b)) if a.is_finite() && b.is_finite() && b >= a => {
                    c.width_s = (a, b)
                }
                _ => {
                    if let Some(hi) = v.f64() {
                        if hi.is_finite() && hi >= c.width_s.0 {
                            c.width_s.1 = hi;
                        } else {
                            return Err(bad(step, k, v));
                        }
                    } else {
                        return Err(bad(step, k, v));
                    }
                }
            }
        }
        _ => return Err(bad(step, k, v)),
    }
    Ok(())
}

/// A `[min, max]` pair of finite numbers with `max >= min`.
fn pair(v: &Value) -> Option<(f64, f64)> {
    let (a, b) = (v.at(0)?.f64()?, v.at(1)?.f64()?);
    (a.is_finite() && b.is_finite() && b >= a).then_some((a, b))
}

fn set_adap(a: &mut AdapPeak, step: &str, k: &str, v: &Value) -> Result<()> {
    if k == "duration" {
        a.duration = pair(v).ok_or_else(|| bad(step, k, v))?;
        return Ok(());
    }
    let x = v
        .f64()
        .filter(|x| x.is_finite() && *x >= 0.0)
        .ok_or_else(|| bad(step, k, v))?;
    match k {
        "noise_factor" => a.noise_factor = x,
        "ppm" => a.ppm = x,
        "abs_da" => a.tol_da = x,
        "smooth_window" => a.smooth_window = x as usize,
        "chrom_threshold" => a.chrom_threshold = x.min(1.0),
        "search_rt" => a.search_rt = x,
        "min_ratio" => a.min_ratio = x,
        _ => return Err(unknown(step, k)),
    }
    Ok(())
}

fn set_axis(r: &mut Recipe, step: &str, k: &str, v: &Value) -> Result<()> {
    r.detect.axis = match (v.str(), r.detect.axis) {
        (Some("ppm"), _) => MassAxis::Ppm,
        (Some("Da"), MassAxis::Da { defect }) => MassAxis::Da { defect },
        (Some("Da"), MassAxis::Ppm) => MassAxis::Da { defect: 0.0 },
        _ => return Err(bad(step, k, v)),
    };
    Ok(())
}

/// Parameters of a feature step that its own executor reads and the recipe of the detection does not hold (`ms2links`): `apply` takes them, `values` has none.
pub const EXECUTOR_ONLY: &[(&str, &str)] = &[("features.ms2_link", "rt_window")];

/// `err.flow.param.unknown` for parameter `k` of instance `step`.
fn unknown(step: &str, k: &str) -> Error {
    Error::new("err.flow.param.unknown")
        .with("instance", step)
        .with("param", k)
}

/// `auto`, `off` and, for `centroid`, `on`.
fn switch(step: &str, k: &str, v: &Value, allow_on: bool) -> Result<crate::lrscreen::Switch> {
    v.str()
        .and_then(|s| crate::lrscreen::Switch::parse(s, allow_on))
        .ok_or_else(|| bad(step, k, v))
}

/// The parameters of the retention-time warp of `features.align`.
fn set_warp(r: &mut Recipe, step: &str, k: &str, v: &Value) -> Result<()> {
    let num = || v.f64().ok_or_else(|| bad(step, k, v));
    let w = &mut r.align.warp;
    match k {
        "rt_warp" => {
            w.method = v
                .str()
                .and_then(crate::rtwarp::Method::parse)
                .ok_or_else(|| bad(step, k, v))?
        }
        "rt_coarse_gap" => w.coarse_gap = num()?,
        "rt_span" => w.span = num()?,
        "rt_inlier" => w.inlier = num()?,
        _ => w.seed = num()? as u64,
    }
    Ok(())
}

/// `mz_offset` of `features.align`: `0`, a number of Da or `auto:MZ[@RT]`.
#[inline(never)]
fn set_mz_offset(r: &mut Recipe, step: &str, k: &str, v: &Value) -> Result<()> {
    let spec = v.str().and_then(|t| mzlab_core::mzcal::Spec::parse(t).ok());
    r.screen.mz_offset = spec.ok_or_else(|| bad(step, k, v))?;
    Ok(())
}

/// `rt_ref` of `features.align`: `off` or `MZ@RT[:SPAN]`.
#[inline(never)]
fn set_rt_ref(r: &mut Recipe, step: &str, k: &str, v: &Value) -> Result<()> {
    let spec = v.str().and_then(crate::rtref_align::parse);
    r.screen.rt_ref = spec.ok_or_else(|| bad(step, k, v))?;
    Ok(())
}

/// An m/z tolerance the plan writes is the user's: the files no longer decide it (`mztol`).
fn set_ppm(r: &mut Recipe, step: &str, k: &str, x: f64) {
    let (at, auto) = match (step, k) {
        ("features.gapfill", _) => (&mut r.fill.ppm, &mut r.mz_auto.fill),
        (_, "ppm") => (&mut r.align.ion.ppm, &mut r.mz_auto.align),
        _ => (&mut r.align.ion.max_ppm_span, &mut r.mz_auto.span),
    };
    (*at, *auto) = (x, false);
}

/// A level or an m/z tolerance the plan writes is the user's: no measured basis. At high resolution the gap filling reads the floor written for the detection.
#[rustfmt::skip]
fn set_level(r: &mut Recipe, k: &str, v: f64) {
    if k == "mz_tol" { r.set_mz_tol(v); r.mz_tol_basis = None; return; }
    if k == "floor" && !r.detect.axis.is_da() { r.fill.floor = v; }
    if k == "floor" { (r.detect.floor, r.floor_basis) = (v, None) } else { (r.detect.min_height, r.min_height_basis) = (v, None) }
}

fn set(r: &mut Recipe, step: &str, k: &str, v: &Value) -> Result<()> {
    let num = || v.f64().ok_or_else(|| bad(step, k, v));
    axis_gate(r, step, k)?;
    let int = || num().map(|x| x as usize);
    match (step, k) {
        ("features.detect", "polarity") => {
            r.detect.polarity = match num()? as i32 {
                0 => None,
                p => Some(p as i8),
            }
        }
        ("features.detect", "floor" | "min_height" | "mz_tol") => set_level(r, k, num()?),
        ("features.detect", "axis") => set_axis(r, step, k, v)?,
        // the defect only exists on the unit axis
        ("features.detect", "mass_defect") => {
            if let MassAxis::Da { defect } = &mut r.detect.axis {
                *defect = num()?;
            }
        }
        ("features.detect", "rt_range") => {
            r.rt_range = rt_range(v).ok_or_else(|| bad(step, k, v))?
        }
        ("features.detect", "budget") => r.detect.budget = int()?,
        ("features.detect", "min_points") => r.detect.min_points = num()? as u32,
        ("features.detect", "max_gap") => r.detect.max_gap = num()? as u32,
        ("features.detect", "long_trace") => r.detect.long_trace = num()? as u32,
        ("features.detect", "merge_overlap") => r.detect.merge_overlap = num()?,
        ("features.detect", "area_from" | "stitch") => set_trace_choice(r, step, k, v)?,
        ("features.detect", "area_base") => set_area_base(r, step, k, v)?,
        ("features.detect", "min_width" | "min_snr" | "min_sigma") => {
            set_gate(&mut r.detect, k, num()?)
        }
        ("features.detect", "grid_touch") => r.detect.grid_touch = num()?,
        ("features.detect", _) if recipe_iso::owns(k) => recipe_iso::set(r, step, k, v)?,
        ("features.detect", _) if PEAK_KEYS.contains(&k) => set_peak(r, step, k, v)?,
        _ if recipe_algo::owns(step, k) => recipe_algo::set(r, step, k, v)?,
        ("features.align", "mode") => {
            r.mode = match v.str() {
                Some("family") => Mode::Family,
                Some("ion") => Mode::Ion,
                _ => return Err(bad(step, k, v)),
            }
        }
        ("features.align", "ppm" | "max_ppm_span") | ("features.gapfill", "ppm") => {
            set_ppm(r, step, k, num()?)
        }
        (_, "tol_da") => set_tol_da(r, step, num()?),
        ("features.align", "rt_gap") => r.align.ion.rt_gap = num()?,
        ("features.align", "drop_artefacts") => {
            r.align.ion.drop_artefacts = v.bool().ok_or_else(|| bad(step, k, v))?
        }
        ("features.align", "cell_snr") => {
            r.align.ion.cell_snr = v.bool().ok_or_else(|| bad(step, k, v))?
        }
        ("features.align", "split_gap") => r.align.ion.split_gap = Some(num()?),
        ("features.align", "rt_warp" | "rt_coarse_gap" | "rt_span" | "rt_inlier" | "rt_seed") => {
            set_warp(r, step, k, v)?
        }
        ("features.align", "link_rt") => r.align.link_rt = num()?,
        ("features.align", "max_span") => r.align.max_span = num()?,
        ("features.align", "min_dependent") => r.align.min_dependent = int()? as u32,
        ("features.align", "weak_files") => r.weak_files = int()?,
        ("features.detect", "centroid") => r.screen.centroid = switch(step, k, v, true)?,
        ("features.align", "recenter") => r.screen.recenter = switch(step, k, v, false)?,
        ("features.align", "mz_offset") => set_mz_offset(r, step, k, v)?,
        ("features.align", "rt_ref") => set_rt_ref(r, step, k, v)?,
        ("features.gapfill", "dedup") => r.screen.dedup = switch(step, k, v, false)?,
        ("features.gapfill", "dedup_overlap") => r.screen.dedup_overlap = Some(num()?),
        ("features.gapfill", "floor") => r.fill.floor = num()?,
        ("features.gapfill", "rt_tol") => r.fill.rt_tol = num()?,
        ("features.gapfill", "min_points") => r.fill.min_points = int()?,
        ("features.gapfill", "max_gap") => r.fill.max_gap = int()?,
        ("features.gapfill", "long_trace") => r.fill.long_trace = int()?,
        ("features.ms2_link", "default_half_window") => r.steps.ms2.default_half_window = num()?,
        ("features.ms2_link", "tol_ppm") => r.steps.ms2.tol_ppm = num()?,
        ("features.ms2_link", "weak") => r.steps.ms2.weak = num()? as f32,
        ("features.ms2_link", "margin_s") => r.steps.ms2.margin_s = num()?,
        (_, _) if EXECUTOR_ONLY.contains(&(step, k)) => {}
        _ => return Err(unknown(step, k)),
    }
    Ok(())
}

/// The m/z tolerances of the recipe: ppm on the ppm axis, `tol_da` (positive) on the unit axis.
fn push_tols(r: &Recipe, step: &str, v: &mut Vec<(&'static str, Value)>) {
    let tols: &[(&'static str, &'static str, f64)] = match step {
        "features.align" => &[
            ("ppm", "tol_da", r.align.ion.ppm),
            ("max_ppm_span", "", r.align.ion.max_ppm_span),
        ],
        "features.gapfill" => &[("ppm", "tol_da", r.fill.ppm)],
        "features.ms2_link" => &[("tol_ppm", "tol_da", r.steps.ms2.tol_ppm)],
        _ => &[],
    };
    for &(ppm, da_name, x) in tols {
        match (r.detect.axis.is_da(), da_name) {
            (false, _) => v.push((ppm, Value::Num(x))),
            (true, "") => {}
            (true, name) => v.push((name, Value::Num(-x))),
        }
    }
}

/// The parameters of the peak model of `features.detect` that the masstrace default does not carry.
fn push_peak(peak: &Peak, v: &mut Vec<(&'static str, Value)>) {
    let n = |x: f64| Value::Num(x);
    if let Peak::CentWave(c) = peak {
        let (a, b) = c.width_s;
        v.push(("ppm", n(c.ppm)));
        v.push(("peak_width_s", Value::Arr(vec![n(a), n(b)])));
        v.push(("snr", n(c.snr)));
        v.push(("broad_peaks", Value::Bool(c.broad.enabled)));
    }
    if let Peak::Adap(a) = peak {
        let (lo, hi) = a.duration;
        v.push(("noise_factor", n(a.noise_factor)));
        v.push(("ppm", n(a.ppm)));
        v.push(("abs_da", n(a.tol_da)));
        v.push(("smooth_window", n(a.smooth_window as f64)));
        v.push(("chrom_threshold", n(a.chrom_threshold)));
        v.push(("search_rt", n(a.search_rt)));
        v.push(("min_ratio", n(a.min_ratio)));
        v.push(("duration", Value::Arr(vec![n(lo), n(hi)])));
    }
}

/// The values of `features.align` (`values`).
fn align_values(r: &Recipe) -> Vec<(&'static str, Value)> {
    let n = |x: f64| Value::Num(x);
    let mut v = vec![
        (
            "mode",
            Value::Str(if r.mode == Mode::Ion { "ion" } else { "family" }.into()),
        ),
        ("rt_gap", n(r.align.ion.rt_gap)),
        ("drop_artefacts", Value::Bool(r.align.ion.drop_artefacts)),
        ("split_gap", r.align.ion.split_gap.map_or(Value::Null, n)),
        ("rt_warp", Value::Str(r.align.warp.method.name().into())),
        ("rt_coarse_gap", n(r.align.warp.coarse_gap)),
        ("rt_span", n(r.align.warp.span)),
        ("rt_inlier", n(r.align.warp.inlier)),
        ("rt_seed", n(r.align.warp.seed as f64)),
        ("link_rt", n(r.align.link_rt)),
        ("max_span", n(r.align.max_span)),
        ("min_dependent", n(f64::from(r.align.min_dependent))),
        ("weak_files", n(r.weak_files as f64)),
        ("recenter", Value::Str(r.screen.recenter.name().into())),
    ];
    v.extend(reference_values(r));
    v.push(("cell_snr", Value::Bool(r.align.ion.cell_snr)));
    v
}

/// `mz_offset` and `rt_ref` of `features.align` as the texts the step reads back.
fn reference_values(r: &Recipe) -> [(&'static str, Value); 2] {
    let rt_ref = r
        .screen
        .rt_ref
        .map_or("off".into(), |s| crate::rtref_align::text(&s));
    [
        ("mz_offset", Value::Str(r.screen.mz_offset.to_string())),
        ("rt_ref", Value::Str(rt_ref)),
    ]
}

/// The values `r` holds for every parameter of `step` that `apply` knows (sorted by name; `mass_defect` only on the unit axis).
pub fn values(r: &Recipe, step: &str) -> Vec<(String, Value)> {
    let n = |x: f64| Value::Num(x);
    let mut v: Vec<(&str, Value)> = match step {
        "features.detect" => {
            let mut v = vec![
                ("polarity", n(r.detect.polarity.map_or(0.0, f64::from))),
                ("floor", n(r.detect.floor)),
                ("min_height", n(r.detect.min_height)),
                ("budget", n(r.detect.budget as f64)),
                ("min_points", n(f64::from(r.detect.min_points))),
                ("max_gap", n(f64::from(r.detect.max_gap))),
                ("long_trace", n(f64::from(r.detect.long_trace))),
                ("merge_overlap", n(r.detect.merge_overlap)),
                ("area_from", Value::Str(area_from(&r.steps.quality).into())),
                (
                    "area_base",
                    choice(r.steps.quality.area_foot, "foot", "zero"),
                ),
                ("stitch", choice(r.detect.stitch_wide, "wide", "strict")),
                ("min_width", n(r.detect.min_width)),
                ("min_snr", n(r.detect.min_snr)),
                ("min_sigma", n(r.detect.min_sigma)),
                ("grid_touch", n(r.detect.grid_touch)),
                ("centroid", Value::Str(r.screen.centroid.name().into())),
            ];
            push_peak(&r.detect.peak, &mut v);
            recipe_iso::values(r, &mut v);
            if let Some((a, b)) = r.rt_range {
                v.push(("rt_range", Value::Arr(vec![n(a), n(b)])));
            }
            match r.detect.axis {
                MassAxis::Ppm => {
                    v.push(("axis", Value::Str("ppm".into())));
                    v.push(("mz_tol", n(r.steps.quality.window_ppm)));
                }
                MassAxis::Da { defect } => {
                    v.push(("axis", Value::Str("Da".into())));
                    v.push(("mass_defect", n(defect)));
                }
            }
            v
        }
        "features.align" => align_values(r),
        "features.gapfill" => vec![
            ("floor", n(r.fill.floor)),
            ("rt_tol", n(r.fill.rt_tol)),
            ("min_points", n(r.fill.min_points as f64)),
            ("max_gap", n(r.fill.max_gap as f64)),
            ("long_trace", n(r.fill.long_trace as f64)),
            ("dedup", Value::Str(r.screen.dedup.name().into())),
            (
                "dedup_overlap",
                n(r.screen
                    .dedup_overlap
                    .unwrap_or(crate::lrscreen_dedup::DEFAULT_OVERLAP)),
            ),
        ],
        "features.ms2_link" => vec![
            ("default_half_window", n(r.steps.ms2.default_half_window)),
            ("weak", n(f64::from(r.steps.ms2.weak))),
            ("margin_s", n(r.steps.ms2.margin_s)),
        ],
        _ => Vec::new(),
    };
    push_tols(r, step, &mut v);
    recipe_algo::values(r, step, &mut v);
    mzlab_core::sortc::slice_by(&mut v, |a, b| a.0.cmp(b.0));
    v.into_iter().map(|(k, x)| (k.to_string(), x)).collect()
}
