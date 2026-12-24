//! The text of `table.trend@1` (`trend/1`): how every feature changes across ordered samples (time points, or before and after a treatment) and a
//! priority score from its trend, its intensity and, with an `annot/1` document, its identification level. Each part and its weight is printed, with the
//! number of points behind the trend, so a two-point change is never read as a curve. It sorts (`rank`): no row is removed. Bytes in, text out, so
//! `flow run` and the browser module `flowcompare` write the same bytes.

use crate::flow_compare::{load, number, param, Loaded};
use crate::flow_kinetic_class_cells::{columns, duplicate_names, mean_of, Col};
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, Value};
use mzlab_core::jsonb::write;
use mzlab_core::kendrick::spearman;
use mzlab_core::statref::{noise_pseudocount, FLOOR};

/// The defaults: fold for a direction, points for a fit, fold of a full trend part, weights of the three parts.
pub const MIN_FOLD: f64 = 2.0;
pub const MIN_FIT: f64 = 4.0;
pub const FULL_FOLD: f64 = 8.0;
pub const WEIGHTS: [f64; 3] = [0.5, 0.3, 0.2];

pub(crate) struct Opts {
    quantity: String,
    min_fold: f64,
    min_fit: usize,
    full_fold: f64,
    w: [f64; 3],
    floor: f64,
    pseudo: Option<f64>,
}

fn opts_of(params: &[(String, Value)]) -> Result<Opts> {
    let n = |k: &str, d: f64| number(params, k).unwrap_or(d);
    let o = Opts {
        quantity: param(params, "quantity")
            .and_then(Value::str)
            .unwrap_or("area")
            .to_string(),
        min_fold: n("min_fold", MIN_FOLD),
        min_fit: n("min_fit", MIN_FIT) as usize,
        full_fold: n("full_fold", FULL_FOLD),
        w: [
            n("w_trend", WEIGHTS[0]),
            n("w_intensity", WEIGHTS[1]),
            n("w_level", WEIGHTS[2]),
        ],
        floor: n("floor", FLOOR),
        pseudo: number(params, "pseudocount"),
    };
    let bad = (o.quantity != "area" && o.quantity != "height")
        || o.min_fold.is_nan()
        || o.min_fold <= 1.0
        || o.min_fit < 2
        || o.full_fold.is_nan()
        || o.full_fold <= 1.0
        || o.w.iter().any(|w| w.is_nan() || *w < 0.0)
        || o.floor.is_nan()
        || o.floor < 0.0
        || o.pseudo.is_some_and(|p| p.is_nan() || p < 0.0);
    if bad {
        return Err(Error::new("err.compare.param").with("detail", "quantity must be area or height, min_fold and full_fold > 1, min_fit >= 2, the weights, the floor and the pseudocount >= 0"));
    }
    Ok(o)
}

/// One condition: its name and its ordered points (time, columns); T0 columns are the point at time 0 when no treated column is at 0.
struct Series {
    name: String,
    points: Vec<(f64, Vec<usize>)>,
    has_t0: bool,
}

fn series_of(cols: &[Col]) -> Vec<Series> {
    let mut names: Vec<String> = Vec::new();
    for c in cols
        .iter()
        .filter(|c| c.role == "sample" && c.time.is_some())
    {
        if !names.contains(&c.cond) {
            names.push(c.cond.clone());
        }
    }
    names
        .into_iter()
        .map(|name| {
            let of = |role: &str, own: bool| -> Vec<usize> {
                (0..cols.len())
                    .filter(|&i| cols[i].role == role && (cols[i].cond == name) == own)
                    .collect()
            };
            let treated: Vec<usize> = of("sample", true)
                .into_iter()
                .filter(|&i| cols[i].time.is_some())
                .collect();
            let mut times: Vec<f64> = treated.iter().filter_map(|&i| cols[i].time).collect();
            crate::sortc::any_by(&mut times, |a, b| a.total_cmp(b));
            times.dedup();
            let mut points: Vec<(f64, Vec<usize>)> = times
                .iter()
                .map(|&t| {
                    (
                        t,
                        treated
                            .iter()
                            .copied()
                            .filter(|&i| cols[i].time == Some(t))
                            .collect(),
                    )
                })
                .collect();
            let t0 = match of("t0", true) {
                v if v.is_empty() => of("t0", false)
                    .into_iter()
                    .filter(|&i| cols[i].cond.is_empty())
                    .collect(),
                v => v,
            };
            let has_t0 = !t0.is_empty() && times.first() != Some(&0.0);
            if has_t0 {
                points.insert(0, (0.0, t0));
            }
            Series {
                name,
                points,
                has_t0,
            }
        })
        .collect()
}

/// The numbers of one feature in one condition.
struct Cell {
    times: Vec<f64>,
    mean: Vec<f64>,
    n: Vec<i64>,
    log2fc: Option<f64>,
    rho: Option<f64>,
    fit: Option<(f64, f64)>,
    direction: &'static str,
    trend: f64,
    max: f64,
}

fn best_condition(cs: &[Cell]) -> usize {
    let score = |i: usize| {
        if cs[i].direction == "unavailable" {
            -1.0
        } else {
            cs[i].trend
        }
    };
    (1..cs.len()).fold(0, |k, i| if score(i) > score(k) { i } else { k })
}

/// Least squares of `y` on `t`: slope and r².
fn line(t: &[f64], y: &[f64]) -> Option<(f64, f64)> {
    let k = t.len() as f64;
    let (mt, my) = (t.iter().sum::<f64>() / k, y.iter().sum::<f64>() / k);
    let (mut stt, mut sty, mut syy) = (0.0, 0.0, 0.0);
    for (a, b) in t.iter().zip(y) {
        stt += (a - mt) * (a - mt);
        sty += (a - mt) * (b - my);
        syy += (b - my) * (b - my);
    }
    (stt > 0.0).then(|| {
        (
            sty / stt,
            if syy > 0.0 {
                sty * sty / (stt * syy)
            } else {
                1.0
            },
        )
    })
}

fn cell(a: &[f64], s: &Series, o: &Opts, pc: f64) -> Cell {
    let (mut times, mut mean, mut n) = (Vec::new(), Vec::new(), Vec::new());
    for (time, cols) in &s.points {
        if let Some((v, count)) = mean_of(a, cols) {
            times.push(*time);
            mean.push(v);
            n.push(count);
        }
    }
    let k = mean.len();
    // 0 over 0 (pseudocount 0, no peak at either end) is no fold, not a full one
    let available = k >= 2 && (!s.has_t0 || times.first() == Some(&0.0));
    let log2fc = available
        .then(|| libm::log2((mean[k - 1] + pc) / (mean[0] + pc)))
        .filter(|f| !f.is_nan());
    let rho = spearman(&times, &mean);
    let logs: Vec<f64> = mean.iter().map(|v| libm::log2(v + pc)).collect();
    let fit = if available && k >= o.min_fit {
        line(&times, &logs)
    } else {
        None
    };
    let cut = libm::log2(o.min_fold);
    let direction = match log2fc {
        _ if !available => "unavailable",
        Some(f) if f >= cut => "rising",
        Some(f) if f <= -cut => "falling",
        _ => "flat",
    };
    // monotonicity: |rho| with 3 points or more; two points are trivially monotonic, so 1 (the row shows n_points)
    let mono = if k >= 3 {
        rho.map_or(0.0, f64::abs)
    } else {
        1.0
    };
    let size = log2fc.map_or(0.0, |f| (f.abs() / libm::log2(o.full_fold)).min(1.0));
    let max = mean.iter().fold(0.0f64, |m, v| m.max(*v));
    Cell {
        times,
        mean,
        n,
        log2fc,
        rho,
        fit,
        direction,
        trend: mono * size,
        max,
    }
}

/// The score of a level of `annot/1`: 1 for 1, 0.75 for 2*, 0.5 for 3*, 0.25 for 4, 0 for 5 or none.
fn level_part(level: Option<&str>) -> f64 {
    match level.and_then(|l| l.chars().next()) {
        Some('1') => 1.0,
        Some('2') => 0.75,
        Some('3') => 0.5,
        Some('4') => 0.25,
        _ => 0.0,
    }
}

/// `id -> level` of an `annot/1` text.
pub(crate) fn levels_of(b: &[u8]) -> Result<Vec<(String, String)>> {
    let bad = |d: &str| Error::new("err.compare.input").with("detail", format!("levels: {d}"));
    let v = parse(b).map_err(|e| bad(&e.to_string()))?;
    if v.get("format").and_then(Value::str) != Some("annot/1") {
        return Err(bad("not an annot/1 document (annot.level)"));
    }
    Ok(v.get("rows")
        .map_or(&[][..], Value::arr)
        .iter()
        .filter_map(|r| {
            Some((
                r.get("id")?.str()?.to_string(),
                r.get("level")?.str()?.to_string(),
            ))
        })
        .collect())
}

struct Built {
    o: Opts,
    l: Loaded,
    series: Vec<Series>,
    pc: (f64, &'static str),
    cells: Vec<Vec<Cell>>,
    levels: Option<Vec<(String, String)>>,
}

fn build(
    params: &[(String, Value)],
    name: &str,
    table: &[u8],
    samples: Option<&[u8]>,
    levels: Option<&[u8]>,
) -> Result<Built> {
    let o = opts_of(params)?;
    let mut l = load(table, name, &o.quantity, None)?;
    l.note_by_name(samples)?;
    duplicate_names(&l)?;
    let cols = columns(&l, samples)?;
    let series: Vec<Series> = series_of(&cols)
        .into_iter()
        .filter(|s| s.points.len() >= 2)
        .collect();
    if series.is_empty() {
        return Err(Error::new("err.trend.points").with("detail", "no condition has two ordered points: give a samples file with times, or names with a time"));
    }
    let levels = levels.map(levels_of).transpose()?;
    let of_role = |role: &str| -> Vec<f64> {
        let cs: Vec<usize> = (0..cols.len()).filter(|&i| cols[i].role == role).collect();
        l.matrix
            .iter()
            .flat_map(|r| cs.iter().map(move |&i| r[i]))
            .collect()
    };
    let pc = match o.pseudo {
        Some(p) => (p, "given"),
        None => noise_pseudocount(of_role("blank"), of_role("t0"), o.floor),
    };
    let cells = l
        .matrix
        .iter()
        .map(|a| series.iter().map(|s| cell(a, s, &o, pc.0)).collect())
        .collect();
    Ok(Built {
        o,
        l,
        series,
        pc,
        cells,
        levels,
    })
}

/// The `trend/1` text of `table` (named `name`) under `params`; `samples` (`samples/1`) and `levels` (`annot/1`) are optional.
pub fn trend_text(
    params: &[(String, Value)],
    name: &str,
    table: &[u8],
    samples: Option<&[u8]>,
    levels: Option<&[u8]>,
) -> Result<String> {
    let b = build(params, name, table, samples, levels)?;
    let top_max = b.cells.iter().flatten().fold(0.0f64, |m, c| m.max(c.max));
    let scores: Vec<(usize, f64, [f64; 3])> = b
        .cells
        .iter()
        .enumerate()
        .map(|(f, cs)| {
            let best = best_condition(cs);
            let lv = b.levels.as_ref().and_then(|v| {
                v.iter()
                    .find(|(id, _)| *id == b.l.ids[f])
                    .map(|x| x.1.as_str())
            });
            let inten = if top_max > 0.0 {
                libm::log10(1.0 + cs[best].max) / libm::log10(1.0 + top_max)
            } else {
                0.0
            };
            let parts = [cs[best].trend, inten, level_part(lv)];
            (
                best,
                parts.iter().zip(b.o.w).map(|(p, w)| p * w).sum(),
                parts,
            )
        })
        .collect();
    let mut order: Vec<usize> = (0..scores.len()).collect();
    crate::sortc::any_by(&mut order, |x, y| scores[*y].1.total_cmp(&scores[*x].1));
    let mut rank = vec![0i64; order.len()];
    for (r, &f) in order.iter().enumerate() {
        rank[f] = r as i64 + 1;
    }
    let rows: Vec<Value> = (0..scores.len())
        .map(|f| row_json(&b, f, scores[f], rank[f]))
        .collect();
    Ok(write(&report(&b, name, table, rows)))
}

#[path = "flow_trend_json.rs"]
mod out;
use out::{report, row_json};
