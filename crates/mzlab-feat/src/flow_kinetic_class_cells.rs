//! The numbers of `table.kinetic_class@1` (`flow_kinetic_class`): the conditions of a table, and for one feature in one condition the replicate means, the
//! ratios, the shape, the class and t1/2. Bytes never come from here: the text is written by the parent module.

use crate::flow_compare::{sample_rows, Loaded};
use crate::flow_kinetic_class::falls::Falls;
use crate::flow_phase_cols::{full_rows, role_and_time};
use crate::kinetic::{choice as best_form, Form, FormBank};
use mzlab_core::error::{Error, Result};

/// One column of the table: its role (`sample`, `t0`, `blank`, `dark`, ...), its time in minutes and its condition (the series of the samples file).
pub(crate) struct Col {
    pub(crate) role: String,
    pub(crate) time: Option<f64>,
    pub(crate) cond: String,
}

/// What one condition holds: the columns of each role, with the shared controls (no series) where the condition has none of its own.
pub(crate) struct Cond {
    pub(crate) name: String,
    pub(crate) times: Vec<f64>,
    pub(crate) at: Vec<Vec<usize>>,
    pub(crate) no_time: Vec<usize>,
    pub(crate) t0: Vec<usize>,
    pub(crate) blank: Vec<usize>,
    pub(crate) dark: Vec<usize>,
    pub(crate) bank: FormBank,
}

/// The numbers of one feature in one condition.
pub(crate) struct Cell {
    pub(crate) class: &'static str,
    pub(crate) reasons: Vec<&'static str>,
    pub(crate) form: Option<(Form, f64)>,
    /// The shapes were limited to rise and fall or formation because the feature rises over T0 by the factor.
    pub(crate) restricted: bool,
    /// The mean course peaks inside the series and ends at or below `drop` x its peak.
    pub(crate) bell: bool,
    pub(crate) max: f64,
    pub(crate) levels: [Option<f64>; 3],
    pub(crate) ratios: [Option<f64>; 3],
    pub(crate) t_max: Option<f64>,
    pub(crate) t_half: Option<[f64; 3]>,
    pub(crate) series: (Vec<f64>, Vec<f64>, Vec<i64>),
}

pub(crate) fn columns(l: &Loaded, samples: Option<&[u8]>) -> Result<Vec<Col>> {
    let rows = samples.map(|s| sample_rows(l, s)).transpose()?;
    let full = samples
        .zip(rows.as_deref())
        .map(|(s, r)| full_rows(s, r))
        .transpose()?
        .unwrap_or_default();
    Ok((0..l.names.len())
        .map(|i| {
            let (role, time, cond) = match rows.as_ref().map(|r| r[i].as_ref()) {
                Some(Some(s)) => {
                    let (r, t) = match &full[i] {
                        Some(f) => role_and_time(&full, f, &s.kind, s.time_min),
                        None => (s.kind.clone(), s.time_min),
                    };
                    (r, t, s.group.clone())
                }
                Some(None) => ("other".to_string(), None, String::new()),
                None => {
                    let (r, t) = mzlab_core::samples::role_and_minutes(&l.names[i]);
                    (r.to_string(), t, String::new())
                }
            };
            // a sample at time 0 is a time zero, as everywhere else
            let role = if role == "sample" && time == Some(0.0) {
                "t0".to_string()
            } else {
                role
            };
            Col { role, time, cond }
        })
        .collect())
}

pub(crate) fn duplicate_names(l: &Loaded) -> Result<()> {
    let low: Vec<String> = l.names.iter().map(|n| n.to_lowercase()).collect();
    match (0..low.len()).find(|&i| low[..i].contains(&low[i])) {
        Some(i) => Err(Error::new("err.compare.duplicate").with(
            "detail",
            format!(
                "the name '{}' is on two columns (the second is column {})",
                l.names[i],
                i + 1
            ),
        )),
        None => Ok(()),
    }
}

/// The conditions in the order of their first injection; a table with no series is one condition with an empty name.
pub(crate) fn conditions(cols: &[Col]) -> Vec<Cond> {
    let mut names: Vec<String> = Vec::new();
    for c in cols.iter().filter(|c| c.role == "sample") {
        if !names.contains(&c.cond) {
            names.push(c.cond.clone());
        }
    }
    let role_cols = |name: &str, role: &str| -> Vec<usize> {
        let own: Vec<usize> = (0..cols.len())
            .filter(|&i| cols[i].role == role && cols[i].cond == name)
            .collect();
        if own.is_empty() {
            (0..cols.len())
                .filter(|&i| cols[i].role == role && cols[i].cond.is_empty())
                .collect()
        } else {
            own
        }
    };
    names
        .into_iter()
        .map(|name| {
            let treated: Vec<usize> = (0..cols.len())
                .filter(|&i| cols[i].role == "sample" && cols[i].cond == name)
                .collect();
            let mut times: Vec<f64> = treated.iter().filter_map(|&i| cols[i].time).collect();
            crate::sortc::any_by(&mut times, |a, b| a.total_cmp(b));
            times.dedup();
            let at = times
                .iter()
                .map(|&t| {
                    treated
                        .iter()
                        .copied()
                        .filter(|&i| cols[i].time == Some(t))
                        .collect()
                })
                .collect();
            let no_time = treated
                .iter()
                .copied()
                .filter(|&i| cols[i].time.is_none())
                .collect();
            let t0 = role_cols(&name, "t0");
            let mut series = times.clone();
            if !t0.is_empty() {
                series.insert(0, 0.0);
            }
            Cond {
                bank: FormBank::new(&series),
                t0,
                blank: role_cols(&name, "blank"),
                dark: role_cols(&name, "dark"),
                name,
                times,
                at,
                no_time,
            }
        })
        .collect()
}

/// Only covered replicates count. A measured zero is still a replicate.
pub(crate) fn mean_of(a: &[f64], cols: &[usize]) -> Option<(f64, i64)> {
    let mut n = 0;
    let sum = cols
        .iter()
        .map(|&i| a[i])
        .filter(|v| v.is_finite())
        .inspect(|_| n += 1)
        .sum::<f64>();
    (n > 0).then(|| (sum / n as f64, n))
}

pub(crate) fn level(a: &[f64], cols: &[usize]) -> Option<f64> {
    cols.iter()
        .map(|&i| a[i])
        .filter(|v| v.is_finite())
        .reduce(f64::max)
}

pub(crate) fn ratio(x: f64, y: Option<f64>, pc: f64) -> Option<f64> {
    y.map(|y| (x + pc) / (y + pc))
}

/// Under 3 points there is no shape: whether the last treated mean is at or below `drop` x the T0 mean (the first point of the series).
fn few_points_fall(c: &Cell, drop: f64) -> bool {
    let y = &c.series.1;
    matches!((y.first(), y.last()), (Some(a), Some(b)) if *b <= drop * a)
}

/// The class of one feature in one condition and why (rules in `CLASS_RULES`).
pub(crate) fn classify(
    c: &Cell,
    pc: f64,
    factor: f64,
    drop: f64,
) -> (&'static str, Vec<&'static str>) {
    let [r_t0, r_blank, r_dark] = c.ratios;
    if c.max <= pc {
        return ("background", vec!["below_pseudocount"]);
    }
    if r_blank.is_some_and(|r| r < factor) {
        return ("background", vec!["blank_level"]);
    }
    let form = c.form.map(|f| f.0);
    if c.levels[0].is_some_and(|t| t > pc) && r_t0.is_some_and(|r| r < factor) {
        return if form == Some(Form::Flat) {
            ("background", vec!["present_at_t0", "flat"])
        } else if form.is_none() && !few_points_fall(c, drop) {
            ("background", vec!["present_at_t0", "few_points"])
        } else {
            ("decreasing", vec!["present_at_t0"])
        };
    }
    if r_dark.is_some_and(|r| r < factor) {
        return ("background", vec!["dark_level"]);
    }
    if c.bell {
        return ("bell", vec!["rise_fall_observed"]);
    }
    let (class, why) = match form {
        Some(Form::Bateman) => ("bell", "rise_fall"),
        Some(Form::Formation) => ("rising", "formation"),
        Some(Form::Decreasing) => ("decreasing", "decay"),
        Some(Form::Flat) => ("background", "flat"),
        None if r_t0.is_some_and(|r| r >= factor) => ("rising", "few_points"),
        None => ("background", "few_points"),
    };
    (
        class,
        if c.restricted {
            vec![why, "rises_over_t0"]
        } else {
            vec![why]
        },
    )
}

/// A course that peaks inside the series and ends at or below `drop` x its peak (the `rises_falls` rule of `statref::shape`, which needs 3 points).
pub(crate) fn is_bell(y: &[f64], drop: f64, pc: f64) -> bool {
    let top = y.iter().copied().fold(0.0f64, f64::max);
    let m = y.iter().position(|&v| v == top).unwrap_or(0);
    y.len() >= 3 && top > pc && m > 0 && m + 1 < y.len() && y[y.len() - 1] <= drop * top
}

/// Half-life (min) of the first-order fall and its 95 % interval, from the points after `from` (`fit_decay`): [t1/2, low, high], each null when not finite.
fn half_life(t: &[f64], y: &[f64], from: usize, falls: &mut Falls) -> Option<[f64; 3]> {
    if t.len() < from + 3 {
        return None;
    }
    Some(falls.of(&t[from..], &y[from..]))
}

/// The point a fall of the class starts from: the first of a decrease, the highest of a rise and fall.
fn fall_from(class: &str, y: &[f64]) -> Option<usize> {
    let top = y.iter().copied().fold(0.0f64, f64::max);
    match class {
        "decreasing" => Some(0),
        "bell" => y.iter().position(|&v| v == top),
        _ => None,
    }
}

pub(crate) fn cell(a: &[f64], c: &Cond, pc: f64, factor: f64, drop: f64) -> Cell {
    cell_with(a, c, pc, factor, drop, &mut Falls::fit())
}

/// `cell` with its fall from `falls`.
pub(crate) fn cell_with(
    a: &[f64],
    c: &Cond,
    pc: f64,
    factor: f64,
    drop: f64,
    falls: &mut Falls,
) -> Cell {
    let (mut times, mut series, mut reps) = (Vec::new(), Vec::new(), Vec::new());
    for (&t, cols) in c.times.iter().zip(&c.at) {
        if let Some((v, n)) = mean_of(a, cols) {
            times.push(t);
            series.push(v);
            reps.push(n);
        }
    }
    let max = series
        .iter()
        .copied()
        .reduce(f64::max)
        .unwrap_or(if c.at.is_empty() { 0.0 } else { f64::NAN });
    let t_max = (max > pc).then(|| times[series.iter().position(|&v| v == max).unwrap_or(0)]);
    let levels = [level(a, &c.t0), level(a, &c.blank), level(a, &c.dark)];
    let bell = is_bell(&series, drop, pc);
    if let Some((v, n)) = mean_of(a, &c.t0) {
        times.insert(0, 0.0);
        series.insert(0, v);
        reps.insert(0, n);
    }
    let mut cl = Cell {
        class: "background",
        reasons: Vec::new(),
        form: None,
        restricted: false,
        bell,
        max,
        levels,
        ratios: levels.map(|l| ratio(max, l, pc)),
        t_max,
        t_half: None,
        series: (times, series, reps),
    };
    if !max.is_finite() && !c.at.is_empty() {
        cl.reasons.push("missing_treated");
    }
    for (i, (cols, reason)) in [
        (&c.t0, "missing_reference"),
        (&c.blank, "missing_blank"),
        (&c.dark, "missing_dark"),
    ]
    .into_iter()
    .enumerate()
    {
        if !cols.is_empty() && levels[i].is_none() {
            cl.reasons.push(reason);
        }
    }
    if !cl.reasons.is_empty() {
        cl.class = "unavailable";
        return cl;
    }
    if max > pc && cl.ratios[1].is_none_or(|r| r >= factor) {
        let mut fits = if cl.series.0.len() == c.times.len() + usize::from(!c.t0.is_empty()) {
            c.bank.fit(&cl.series.1)
        } else {
            FormBank::new(&cl.series.0).fit(&cl.series.1)
        };
        let all = best_form(&fits);
        // a feature that rises over T0 by the factor cannot be flat or a decay: only rise and fall or formation compete
        if cl.ratios[0].is_some_and(|r| r >= factor) {
            fits.retain(|f| matches!(f.form, Form::Bateman | Form::Formation));
        }
        cl.form = best_form(&fits);
        cl.restricted = cl.form.map(|f| f.0) != all.map(|f| f.0);
    }
    (cl.class, cl.reasons) = classify(&cl, pc, factor, drop);
    let (t, y, _) = &cl.series;
    cl.t_half = fall_from(cl.class, y).and_then(|from| half_life(t, y, from, falls));
    cl
}
