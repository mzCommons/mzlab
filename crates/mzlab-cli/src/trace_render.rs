//! The document or CSV of a `trace chrom` / `trace xic` answer: the points inside the window, the opt-in array beside them (`ions`, `mz`), the `--n` thinning and its evidence.

use mzlab_core::error::{Error, Result};

use super::cap::Cap;
use super::{tail, Answer};
use crate::extract::{self, Sample};

/// What `--n` did to the points of the window: (max points per extreme, points before, points kept).
pub(crate) type Thinning = (usize, usize, usize);

/// The document or CSV of `a` inside `win`, with the ion-scale tokens of the trace (`trace xic --ions`, the `ions` of `/api/xicions`, one per point of the answer): they are cut by the
/// same window as the points and written as the `ions` member after `points`, or as a third CSV column. With `thin` it keeps the points `reduce_minmax` keeps
/// (the route's tokens, unchanged) and logs it in the evidence.
pub(crate) fn render_thin(
    a: Answer,
    s: &Sample,
    win: Option<(f64, f64)>,
    csv: bool,
    id: &str,
    ions: Option<&[&str]>,
    cap: Cap,
) -> Result<(String, Option<Thinning>, usize)> {
    render_named(&a, s, win, csv, id, ions.map(|i| ("ions", i)), cap)
}

/// Filter `(x, y)` (and optional `ions`) inside `win` in one pass, parsing each `x` token at most once.
fn filter_window<'a>(
    x: &[&'a str],
    y: &[&'a str],
    ions: Option<&[&'a str]>,
    win: Option<(f64, f64)>,
) -> (Vec<(&'a str, &'a str)>, Vec<&'a str>) {
    let mut pts = Vec::with_capacity(x.len());
    let mut cut = Vec::with_capacity(if ions.is_some() { x.len() } else { 0 });
    for (idx, (&a, &b)) in x.iter().zip(y).enumerate() {
        let keep = win.is_none_or(|(lo, hi)| a.parse::<f64>().is_ok_and(|v| v >= lo && v <= hi));
        if keep {
            pts.push((a, b));
            if let Some(i) = ions {
                cut.push(i[idx]);
            }
        }
    }
    (pts, cut)
}

/// Format `"<lane>":[...],<ev>` directly without allocating an intermediate `cut.join(",")` String.
fn lane_tail(lane: &str, cut: &[&str], ev: &str) -> String {
    let items: usize = cut.iter().map(|s| s.len() + 1).sum();
    let mut t = String::with_capacity(lane.len() + 6 + items + ev.len());
    t.push('"');
    t.push_str(lane);
    t.push_str("\":[");
    for (i, s) in cut.iter().enumerate() {
        if i > 0 {
            t.push(',');
        }
        t.push_str(s);
    }
    t.push_str("],");
    t.push_str(ev);
    t
}

/// `render_thin` with the name of the opt-in array: `ions` (`trace xic --ions`) or `mz` (`trace chrom --with-mz`); the name is also the JSON member and the CSV column.
pub(crate) fn render_named(
    a: &Answer,
    s: &Sample,
    win: Option<(f64, f64)>,
    csv: bool,
    id: &str,
    named: Option<(&str, &[&str])>,
    cap: Cap,
) -> Result<(String, Option<Thinning>, usize)> {
    let ions = named.map(|n| n.1);
    let lane = named.map_or("ions", |n| n.0);
    if a.schema == "uvband/1" {
        if csv {
            // the band is a document of its own (uvband/1): no rt,intensity table to print
            return Err(Error::new("err.cli.format.csvNotUvAuto"));
        }
        let doc = format!(
            "{{\"schema\":\"uvband/1\",\"id\":{},{},{},{}}}",
            extract::jstr(id),
            tail(&s.name, s),
            format_args!("\"evidence\":{{{}}}", a.evidence),
            &a.text[1..a.text.len() - 1]
        );
        return Ok((doc, None, 0));
    }
    let bad = || Error::new("error.badIndex");
    let x = extract::tokens(&a.text, "rt")
        .or_else(|| extract::tokens(&a.text, "t"))
        .ok_or_else(bad)?;
    let y = extract::tokens(&a.text, "y").ok_or_else(bad)?;
    let x = stated_times(x, s, id, csv);
    if ions.is_some_and(|i| i.len() != x.len()) {
        // a trace and its ions are one question: a length that differs is a broken answer, not a trace to print
        return Err(bad());
    }
    let (mut pts, mut cut) = filter_window(&x, &y, ions, win);
    let before = pts.len();
    let mut thinning = cap.n().map(|n| thin_points(&mut pts, &mut cut, n));
    // the default cap says nothing about a trace it left whole
    if cap.quiet_if_whole() && thinning.is_some_and(|(_, b, k)| b == k) {
        thinning = None;
    }
    if csv {
        let doc = csv_text(&pts, ions.map(|_| cut.as_slice()), lane);
        return Ok((doc, thinning, before));
    }
    let head = format!(
        "\"id\":{},{},\"x_unit\":\"min\",\"y_unit\":{}",
        extract::jstr(id),
        tail(&s.name, s),
        extract::jstr(&a.y_unit)
    );
    let window = win.map_or("null".to_string(), |(l, h)| {
        format!("[{},{}]", extract::jnum(l), extract::jnum(h))
    });
    // the thinning member exists when --n was given or the default cap dropped points, so a whole trace keeps its bytes
    let thinned = thinning.map_or(String::new(), |(n, b, k)| {
        let by = if cap == Cap::Default { ",\"cap\":\"default\"" } else { "" };
        format!(",\"thinning\":{{\"max_points_per_extreme\":{n},\"points_before\":{b},\"points_kept\":{k},\"points_dropped\":{}{by}}}", b - k)
    });
    let ev = format!(
        "\"evidence\":{{{},\"points_in_source\":{},\"rt_window_min\":{window}{thinned}}}",
        a.evidence,
        x.len()
    );
    // the ions array follows the points; it goes in the tail, so a trace without the opt-in keeps its bytes
    let tail = if ions.is_some() {
        lane_tail(lane, &cut, &ev)
    } else {
        ev
    };
    Ok((
        extract::points_doc(a.schema, &head, &pts, &tail),
        thinning,
        before,
    ))
}

/// The times `x` of a trace as the answer shows them. The scans of a file that states no retention time have a 0 that is only a position:
/// the answer holds their points and no time.
fn stated_times<'a>(x: Vec<&'a str>, s: &Sample, id: &str, csv: bool) -> Vec<&'a str> {
    let own_clock = ["srm:", "uv:", "an:"].iter().any(|f| id.starts_with(f));
    if s.routes.idx.no_times() && !own_clock {
        vec![if csv { "" } else { "null" }; x.len()]
    } else {
        x
    }
}

/// Keeps the points (and their ions, when there are any) that `reduce_minmax` keeps out of `pts`: the route's tokens, unchanged.
fn thin_points(pts: &mut Vec<(&str, &str)>, cut: &mut Vec<&str>, n: usize) -> Thinning {
    let before = pts.len();
    let yv: Vec<f64> = pts
        .iter()
        .map(|p| p.1.parse().unwrap_or(f64::NAN))
        .collect();
    let keep = mzlab_core::analog::reduce_minmax_indices(before, &yv, n);
    // `reduce_minmax_indices` returns strictly ascending indices, so compacting in place is safe.
    for (dst, &src) in keep.iter().enumerate() {
        pts[dst] = pts[src];
        if !cut.is_empty() {
            cut[dst] = cut[src];
        }
    }
    pts.truncate(keep.len());
    if !cut.is_empty() {
        cut.truncate(keep.len());
    }
    (n, before, pts.len())
}

/// The CSV of a trace: `rt_min,intensity`, plus `ions` with the ion-scale tokens.
fn csv_text(pts: &[(&str, &str)], ions: Option<&[&str]>, lane: &str) -> String {
    let Some(cut) = ions else {
        return extract::points_csv("rt_min", "intensity", pts);
    };
    let data_bytes: usize = pts
        .iter()
        .zip(cut)
        .map(|(p, i)| p.0.len() + p.1.len() + i.len() + 3)
        .sum();
    let mut t = String::with_capacity(18 + lane.len() + data_bytes);
    t.push_str("rt_min,intensity,");
    t.push_str(lane);
    t.push('\n');
    for (p, i) in pts.iter().zip(cut) {
        t.push_str(p.0);
        t.push(',');
        t.push_str(p.1);
        t.push(',');
        t.push_str(i);
        t.push('\n');
    }
    t
}
