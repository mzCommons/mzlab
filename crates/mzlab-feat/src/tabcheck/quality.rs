//! The quality of a series file by file, `series-qc/1` (`docs/schemi/series-qc-1.json`): peaks and total area against the median file, RT shift, the area of
//! an internal standard and the signals of the blanks, each beside the limit it is read against. A short text for a person or the assistant. The measures
//! are those of `tabcheck/1` (raw areas, rows of the view); nothing here removes a file or a row.

use super::basic::{blank_rows, shifts, BLANK_RATIO, RT_DRIFT_FWHM, SIZE_MIN_SHARE};
use super::*;
use crate::norm::{standard, Method, Reference};

pub const SCHEMA: &str = "series-qc/1";
/// Largest change of the standard from its median that passes when the caller gives none: 50 to 150 %.
pub const CONTROL_CHANGE: f64 = 0.5;
/// Rows of the blanks the text lists.
const BLANK_ROWS: usize = 10;

/// What the user chooses.
#[derive(Debug, Clone, Default)]
pub struct Asked {
    /// Id of the row of the internal standard; without it the one the view normalises on, if any.
    pub control: Option<u32>,
    /// Limit of the change of its area; `CONTROL_CHANGE` without it.
    pub control_change: Option<f64>,
}

/// The standard: its row, the median of its areas and the limit.
struct Control {
    row: usize,
    median: f64,
    limit: f64,
}

fn control(e: &Env, view: Option<&View>, asked: &Asked) -> Result<Option<Control>> {
    let limit = asked.control_change.unwrap_or(CONTROL_CHANGE);
    if !(limit.is_finite() && limit > 0.0) {
        return Err(Error::new("err.series_qc.limit"));
    }
    let row = match (asked.control, view.map(|v| &v.method)) {
        (Some(id), _) => Some(standard(e.t, &Reference::Id(id))?),
        (None, Some(Method::Istd(r))) => standard(e.t, r).ok(),
        _ => None,
    };
    Ok(row.map(|row| Control {
        row,
        median: median(pool(e).iter().filter_map(|&k| e.area(row, k)).collect()),
        limit,
    }))
}

/// The injections that are read: neither blank nor dark.
fn pool(e: &Env) -> Vec<usize> {
    let live = e.live.iter().copied();
    live.filter(|k| !e.blanks.contains(k)).collect()
}

/// The measures of one file.
struct Line {
    peaks: usize,
    peaks_ratio: Option<f64>,
    total_ratio: Option<f64>,
    shift: Option<f64>,
    control: Option<f64>,
    flags: Vec<&'static str>,
}

/// `a / b` when it is a number.
fn ratio(a: f64, b: f64) -> Option<f64> {
    Some(a / b).filter(|x| x.is_finite())
}

/// One line per file of the table, in its order. Blanks and dark files are measured and never flagged.
fn lines(e: &Env, rt: Option<&basic::Shifts>, ctl: Option<&Control>) -> Vec<Line> {
    let n = e.t.n_files;
    let sum = |k: usize| e.rows.iter().filter_map(|&r| e.area(r, k)).sum::<f64>();
    let peaks = |k: usize| e.rows.iter().filter(|&&r| e.area(r, k).is_some()).count();
    let (counts, totals): (Vec<usize>, Vec<f64>) = (0..n).map(|k| (peaks(k), sum(k))).unzip();
    let read = pool(e);
    let mid_count = median(read.iter().map(|&k| counts[k] as f64).collect());
    let mid_total = median(read.iter().map(|&k| totals[k]).collect());
    let line = |k: usize| {
        let at = rt.and_then(|s| s.files.iter().position(|&f| f == k).map(|i| s.per_file[i]));
        let mut l = Line {
            peaks: counts[k],
            peaks_ratio: ratio(counts[k] as f64, mid_count),
            total_ratio: ratio(totals[k], mid_total),
            shift: at.filter(|x| x.is_finite()),
            control: ctl.and_then(|c| ratio(e.area(c.row, k)?, c.median)),
            flags: Vec::new(),
        };
        if !read.contains(&k) {
            return l;
        }
        let low = |x: Option<f64>| x.is_some_and(|x| x < SIZE_MIN_SHARE);
        let marks = [
            ("few_peaks", low(l.peaks_ratio)),
            ("low_total", low(l.total_ratio)),
            ("rt_shift", l.shift.is_some_and(|x| x.abs() > e.fwhm)),
            ("control_missing", ctl.is_some() && l.control.is_none()),
            (
                "control",
                ctl.is_some_and(|c| l.control.is_some_and(|x| (x - 1.0).abs() > c.limit)),
            ),
        ];
        l.flags = marks.iter().filter(|m| m.1).map(|m| m.0).collect();
        l
    };
    (0..n).map(line).collect()
}

fn files_json(o: &mut Out, e: &Env, lines: &[Line]) {
    let short = |x: Option<f64>| x.map(|v| round(v, 4));
    for (k, l) in lines.iter().enumerate() {
        let s = &e.s[k];
        o.raw(if k > 0 { ",{\"file\":" } else { "{\"file\":" })
            .str(&s.file);
        o.raw(",\"kind\":").str(&s.kind).raw(",\"order\":");
        o.int(i64::from(s.order)).raw(",\"peaks\":");
        o.int(l.peaks as i64).raw(",\"peaks_ratio\":");
        o.opt(short(l.peaks_ratio)).raw(",\"total_ratio\":");
        o.opt(short(l.total_ratio)).raw(",\"rt_shift_min\":");
        o.opt(short(l.shift)).raw(",\"control_ratio\":");
        o.opt(short(l.control)).raw(",\"flags\":[");
        for (i, f) in l.flags.iter().enumerate() {
            o.raw(if i > 0 { "," } else { "" }).str(f);
        }
        o.raw("]}");
    }
}

fn rt_json(o: &mut Out, e: &Env, rt: &std::result::Result<basic::Shifts, &'static str>) {
    o.raw("],\"rt\":{\"limit_min\":").num(round(e.fwhm, 5));
    o.raw(",\"range_limit_min\":")
        .num(round(RT_DRIFT_FWHM * e.fwhm, 5));
    let (common, range, missing) = match rt {
        Ok(s) => {
            let v = s.per_file.iter().copied().filter(|x| x.is_finite());
            let (lo, hi) = v.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| {
                (a.min(x), b.max(x))
            });
            (s.common, Some(hi - lo).filter(|x| x.is_finite()), None)
        }
        Err(what) => (0, None, Some(what)),
    };
    o.raw(",\"common_rows\":").int(common as i64);
    o.raw(",\"range_min\":").opt(range.map(|x| round(x, 5)));
    o.raw(",\"over\":");
    o.raw(match range {
        Some(x) if x > RT_DRIFT_FWHM * e.fwhm => "true",
        Some(_) => "false",
        None => "null",
    });
    o.raw(",\"missing\":");
    match missing {
        Some(m) => o.str(m),
        None => o.raw("null"),
    };
    o.raw("}");
}

fn blanks_json(o: &mut Out, e: &Env) {
    o.raw(",\"blanks\":{\"files\":").int(e.blanks.len() as i64);
    o.raw(",\"ratio_limit\":").num(BLANK_RATIO);
    let read = !e.blanks.is_empty() && !e.samples.is_empty();
    let (hit, with) = if read { blank_rows(e) } else { (Vec::new(), 0) };
    let count = |n: usize| read.then_some(n as f64);
    o.raw(",\"rows_with_peak\":").opt(count(with));
    o.raw(",\"rows_below\":").opt(count(hit.len()));
    o.raw(",\"rows\":[");
    for (i, (r, _)) in hit.iter().take(BLANK_ROWS).enumerate() {
        o.raw(if i > 0 { "," } else { "" }).int(i64::from(e.id(*r)));
    }
    o.raw("]}");
}

fn control_json(o: &mut Out, e: &Env, ctl: Option<&Control>) {
    o.raw(",\"control\":");
    let Some(c) = ctl else {
        o.raw("null");
        return;
    };
    let v: Vec<f64> = pool(e).iter().filter_map(|&k| e.area(c.row, k)).collect();
    let spread = Some(cv(&v)).filter(|x| x.is_finite());
    o.raw("{\"id\":").int(i64::from(e.id(c.row)));
    o.raw(",\"mz\":").num(round(e.t.mz[c.row], 4));
    o.raw(",\"rt\":").num(round(e.t.rt[c.row], 3));
    o.raw(",\"change_limit\":").num(c.limit);
    o.raw(",\"files\":").int(v.len() as i64);
    o.raw(",\"cv\":").opt(spread.map(|x| round(x, 4))).raw("}");
}

/// The `series-qc/1` text of `t`: one `Sample` per file, the rows of `view` when there is one.
pub fn to_json(
    t: &Aligned,
    samples: &[Sample],
    view: Option<&View>,
    opts: &Options,
    asked: &Asked,
) -> Result<String> {
    if samples.len() != t.n_files {
        return Err(Error::new("error.badView"));
    }
    let caps = Caps {
        rows: ROWS_CAP,
        pairs: 0,
    };
    let e = env::build(t, samples, view, opts, caps);
    let ctl = control(&e, view, asked)?;
    let rt = shifts(&e);
    let lines = lines(&e, rt.as_ref().ok(), ctl.as_ref());
    let mut o = Out::default();
    o.raw("{\"schema\":").str(SCHEMA).raw(",\"rows\":");
    o.int(t.len() as i64).raw(",\"considered\":");
    o.int(e.rows.len() as i64).raw(",\"flagged_files\":");
    o.int(lines.iter().filter(|l| !l.flags.is_empty()).count() as i64);
    o.raw(",\"ratio_limit\":")
        .num(SIZE_MIN_SHARE)
        .raw(",\"files\":[");
    files_json(&mut o, &e, &lines);
    rt_json(&mut o, &e, &rt);
    blanks_json(&mut o, &e);
    control_json(&mut o, &e, ctl.as_ref());
    o.raw("}");
    Ok(o.0)
}
