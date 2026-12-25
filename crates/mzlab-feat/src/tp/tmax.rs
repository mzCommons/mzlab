//! The time of the maximum of a product over the half-life of the parent, per series of the samples (`group`), for the table of the products. Both numbers
//! are the ones of `groups/1` (mean of the replicates at each treated time, `kin_decay::decay` of the parent), so the page shows one half-life per series.
//! A product with its maximum at the last time of a series is still rising there: its ratio is a lower bound (`mzlab_core::kinetics::tmax`).

use mzlab_core::json::{round, Out, Value};
use mzlab_core::jsonb::{num, opt, text, write, Obj};
use mzlab_core::kinetics::tmax::{ratio, summary, Ratio};

use super::*;
use crate::groups::{any_measured, areas};
use crate::kin_decay::{decay, Point};
use crate::samples::Sample;

/// One series: its treated files grouped by time, ascending, and the half-life of the parent in it.
pub(super) struct Course {
    id: String,
    times: Vec<(f64, Vec<usize>)>,
    half_life: f64,
}

/// The mean area of a row at each time where a file measured it, and whether a replicate was detected there.
fn points(t: &Aligned, row: usize, times: &[(f64, Vec<usize>)]) -> Vec<(Point, bool)> {
    let cells = row * t.n_files..(row + 1) * t.n_files;
    let (area, state) = (&t.area[cells.clone()], &t.state[cells]);
    let at = |(time, files): &(f64, Vec<usize>)| {
        let (n_det, used) = areas(area, state, files);
        let mean = used.iter().sum::<f64>() / used.len().max(1) as f64;
        let p = Point {
            time: *time,
            area: mean,
            height: 0.0,
        };
        (p, n_det > 0)
    };
    let known = times.iter().filter(|x| any_measured(state, &x.1));
    known.map(at).collect()
}

/// The series where the parent of the block has a half-life, in the order of the files; none for a table without the block or without the parent.
pub(super) fn courses(t: &Aligned, s: &[Sample]) -> Vec<Course> {
    if t.tp.is_empty() || t.tp.len() != t.len() || t.tp.parent_row == NO_PARENT {
        return Vec::new();
    }
    let mut out: Vec<Course> = Vec::new();
    for (k, f) in s.iter().enumerate().take(t.n_files) {
        let Some(m) = f.time_min.filter(|_| f.kind == "sample") else {
            continue;
        };
        let at = out
            .iter()
            .position(|c| c.id == f.group)
            .unwrap_or(out.len());
        if at == out.len() {
            out.push(Course {
                id: f.group.clone(),
                times: Vec::new(),
                half_life: f64::NAN,
            });
        }
        let times = &mut out[at].times;
        match times.iter().position(|x| x.0 >= m) {
            Some(i) if times[i].0 == m => times[i].1.push(k),
            i => times.insert(i.unwrap_or(times.len()), (m, vec![k])),
        }
    }
    out.retain_mut(|c| {
        // a time where the parent was not detected takes no part in its decay
        let all = points(t, t.tp.parent_row as usize, &c.times);
        let seen: Vec<Point> = all.into_iter().filter(|p| p.1).map(|p| p.0).collect();
        let d = decay(&seen);
        c.half_life = d
            .and_then(|d| d.half_life)
            .map_or(f64::NAN, |h| round(h, 6));
        c.half_life > 0.0
    });
    out
}

/// The object of a row: `{"series":[{"id","t_max","parent_half_life","value","still_rising"}],"n","n_still_rising","median","min","max","at_least"}` of a row, or `null` for the
/// parent and for a row with no area in the series.
fn row(t: &Aligned, r: usize, courses: &[Course]) -> Value {
    if r == t.tp.parent_row as usize {
        return Value::Null;
    }
    let (mut all, mut list): (Vec<Ratio>, Vec<Value>) = (Vec::new(), Vec::new());
    for c in courses {
        let p = points(t, r, &c.times);
        let top = p.iter().fold(0.0, |m: f64, x| m.max(x.0.area));
        let at = p.iter().position(|x| x.0.area == top);
        // present in the series: detected at one time at least
        let Some(at) = at.filter(|_| top > 0.0 && p.iter().any(|x| x.1)) else {
            continue;
        };
        let (t_max, last) = (p[at].0.time, p[p.len() - 1].0.time);
        let rising = at + 1 == p.len();
        let Some(x) = ratio(t_max, last, c.half_life, rising) else {
            continue;
        };
        all.push(x);
        let o = Obj::new()
            .put("id", text(&c.id))
            .put("t_max", num(t_max))
            .put("parent_half_life", num(c.half_life))
            .put("value", opt(Some(round(x.value, 4))))
            .b("still_rising", rising);
        list.push(o.done());
    }
    let series = Obj::new().put("series", Value::Arr(list));
    summary(&all).map_or(Value::Null, |s| series.extend(s).done())
}

/// The key `tmax_over_half_life` of a row; nothing when no series has a half-life.
pub(super) fn row_json(o: &mut Out, t: &Aligned, r: usize, courses: &[Course]) {
    if !courses.is_empty() {
        o.raw(",\"tmax_over_half_life\":")
            .raw(&write(&row(t, r, courses)));
    }
}
