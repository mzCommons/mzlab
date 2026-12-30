//! Matrix effect of `quant.curve@1`: standards with a `matrix` cell are a second series of the same analyte. Its line is fitted like the solvent
//! one and `pct` = 100 × (slope in matrix / slope in solvent − 1), with `u_pct` its standard uncertainty from the standard errors of the two
//! slopes. A number only when both lines pass (ICH M10 §3.2.5.2); the log names the line that did not.

use super::checks::{same, standards_within};
use super::*;

/// ICH M10 (2022) §3.2.5.2: at least 75 % of the standards within tolerance, on six levels or more.
const SHARE: f64 = 0.75;
const LEVELS: usize = 6;

/// One line with what decides whether it can be compared.
struct Line {
    b: Option<f64>,
    s_b: Option<f64>,
    used: usize,
    standards: (usize, usize),
    passes: bool,
}

fn line(f: Option<&Fit>, range: (f64, f64), points: &[Point]) -> Line {
    // levels under the range of the line (not detected, or cut by the user) are outside it
    let standards = standards_within(f, range, points, range.0);
    let mut levels: Vec<f64> = Vec::new();
    for p in points.iter().filter(|p| p.out.is_none() && p.x > 0.0) {
        if !levels.iter().any(|x| same(*x, p.x)) {
            levels.push(p.x);
        }
    }
    let share = standards.1 as f64 >= SHARE * standards.0 as f64;
    Line {
        b: f.map(|f| f.b),
        s_b: f.and_then(|f| f.s_b),
        used: points.iter().filter(|p| p.out.is_none()).count(),
        standards,
        passes: levels.len() >= LEVELS && share && f.is_some_and(|f| f.b > 0.0),
    }
}

/// The matrix effect of two passing lines and its standard uncertainty, both in percent.
fn effect(solvent: &Line, matrix: &Line) -> Option<(f64, Option<f64>)> {
    if !(solvent.passes && matrix.passes) {
        return None;
    }
    let (s, m) = (solvent.b?, matrix.b?);
    let ratio = m / s;
    let u = (solvent.s_b.zip(matrix.s_b)).map(|(us, um)| {
        let (us, um) = (us / s, um / m);
        100.0 * ratio * (us * us + um * um).sqrt()
    });
    Some((100.0 * (ratio - 1.0), u))
}

/// The curve note of a standard: why it is out of its line, or `matrix_standard` for one read on the solvent line without being a point of it.
pub(super) fn standard_note(
    points: &[Point],
    s: &str,
    left_out: Option<&'static str>,
) -> &'static str {
    if points.iter().any(|p| p.std.sample == s) {
        left_out.unwrap_or("ok")
    } else {
        "matrix_standard"
    }
}

impl<'a> Run<'a> {
    /// The matrices of an analyte's standards, when it also has standards in solvent; empty otherwise (the line is then fitted on all).
    pub(super) fn matrices(&self, a: &str) -> Vec<&'a str> {
        let mut solvent = false;
        let mut out: Vec<&'a str> = Vec::new();
        for s in self.here() {
            let t = self.info(a, s);
            if t.role != "standard" {
                continue;
            }
            if t.matrix.is_empty() {
                solvent = true;
            } else if !out.contains(&t.matrix.as_str()) {
                out.push(&t.matrix);
            }
        }
        if !solvent {
            out.clear();
        }
        out
    }

    /// The standards of an analyte, each in the fit or left out with a line of the log.
    pub(super) fn points(
        &mut self,
        a: &str,
        istd: Option<&str>,
        unit: &str,
        series: Option<&str>,
    ) -> Vec<Point<'a>> {
        let mut points = Vec::new();
        for s in self.here() {
            let t = self.info(a, s);
            // `series` = the standards of one matrix ("" = solvent); `None` = all of them
            if t.role != "standard" || series.is_some_and(|m| t.matrix != m) {
                continue;
            }
            let own = t.conc.unwrap_or(0.0);
            let x = conc_in(own, &t.unit, unit).unwrap_or(own); // `unit` refused the units that have no factor
            if t.unit != unit {
                let note = format!("{own} {} -> {x} {unit}", t.unit);
                self.note(a, s, "applied", "unit_converted", &note);
            }
            let y = self.response(a, istd, s).2;
            let (state, sn) = self.value(a, s);
            let mut p = Point {
                std: t,
                x,
                y: y.ok(),
                w: None,
                out: y.err(),
                state,
                sn,
            };
            if let Some(why) = self.set.user_excluded(a, s) {
                p.out = Some("excluded_by_user");
                self.note(a, s, "excluded", "excluded_by_user", &why);
            } else if let Some(reason) = p.out {
                self.note(a, s, "excluded", reason, "");
            }
            if let Some(yv) = p.y {
                p.w = self.set.weight.of(x, yv);
                if p.out.is_none() && p.w.is_none() {
                    p.out = Some("weight_undefined");
                    self.note(a, s, "excluded", "weight_undefined", "");
                } else if p.out.is_none() && yv <= 0.0 {
                    // a blank-subtracted area or a ratio can be ≤ 0: it stays in the fit, but never unseen
                    self.note(a, s, "kept", "response_not_positive", &format!("{yv}"));
                }
            }
            points.push(p);
        }
        points
    }

    /// `matrix_effect`: one element for each matrix, in the order met. Absent without a solvent and a matrix series.
    pub(super) fn write_matrix_effect(
        &mut self,
        o: &mut Out,
        (a, istd, unit): (&str, Option<&str>, &str),
        (f, range, points): (Option<&Fit>, (f64, f64), &[Point]),
        matrices: &[&str],
    ) {
        if matrices.is_empty() {
            return;
        }
        let solvent = line(f, range, points);
        let linear = self.set.model == Model::Linear;
        o.raw(",\"matrix_effect\":[");
        for (k, m) in matrices.iter().enumerate() {
            self.note(a, "", "applied", "matrix_line", m);
            let points = self.points(a, istd, unit, Some(m));
            let used: Vec<&Point> = points.iter().filter(|p| p.out.is_none()).collect();
            let xs: Vec<f64> = used.iter().map(|p| p.x).collect();
            let ys: Vec<f64> = used.iter().filter_map(|p| p.y).collect();
            let ws: Vec<f64> = used.iter().filter_map(|p| p.w).collect();
            let f = fit(&xs, &ys, &ws, self.set.model, self.set.zero).ok();
            let above = xs.iter().copied().filter(|x| *x > 0.0);
            let range = (
                above.clone().fold(f64::INFINITY, f64::min),
                above.fold(f64::NEG_INFINITY, f64::max),
            );
            let matrix = line(f.as_ref(), range, &points);
            let got = effect(&solvent, &matrix).filter(|_| linear);
            if got.is_none() {
                let why = match (linear, solvent.passes, matrix.passes) {
                    (false, _, _) => "model_not_linear",
                    (_, false, false) => "both_lines",
                    (_, false, _) => "solvent_line",
                    _ => "matrix_line",
                };
                let note = format!("{m}: {why}");
                self.note(a, "", "limit_not_computed", "no_matrix_effect", &note);
            }
            o.raw(if k > 0 {
                ",{\"matrix\":"
            } else {
                "{\"matrix\":"
            })
            .str(m);
            o.raw(",\"b\":").opt(matrix.b);
            o.raw(",\"s_b\":").opt(matrix.s_b);
            o.raw(",\"solvent_s_b\":").opt(solvent.s_b);
            o.raw(",\"n\":").int(matrix.used as i64);
            o.raw(",\"standards\":{\"n\":")
                .int(matrix.standards.0 as i64);
            o.raw(",\"within\":").int(matrix.standards.1 as i64);
            o.raw("},\"pct\":").opt(got.map(|g| g.0));
            o.raw(",\"u_pct\":").opt(got.and_then(|g| g.1)).raw("}");
        }
        o.raw("]");
    }
}

#[cfg(test)]
#[path = "curve_matrix_tests.rs"]
mod tests;
