//! The text of `quant.curve@1`: calibration lines fitted to the integrated peaks of the standards (`mzlab_core::calib`), the back-calculation of every
//! standard and of the unknowns, LOD/LOQ by two named conventions, as a `calibration/1` JSON and a long CSV of concentrations. Inputs are read by
//! `curve_read.rs`, outputs written by `curve_write.rs`. Every automatic choice (a row skipped, a peak cut at the window edge kept, an S/N not used, a
//! point left out or kept with a doubtful response, a unit that differs, the range, a limit not computed) is a line of `log`; outliers only on the
//! user's `exclude`. Bytes in, text out: `flow run` and `flowcal`.

#[path = "curve_ratio.rs"]
pub(super) mod ratio;

use mzlab_core::calib::{fit, Fit, Model};
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{Out, Value};
use mzlab_feat::value_state::under_loq;

use super::curve_read::{
    bad_param, parse_responses, settings, standards_of, Resp, Settings, Skipped, Std,
};
use super::curve_write::{
    accuracy, limits, opt_csv, opt_str, sn_limit, write_log, write_points, Log, Point,
};
use super::quant::quoted;

/// ICH Q2(R2) §3.2.4: LOD = 3.3σ/S and LOQ = 10σ/S with σ the residual standard deviation of the line; S/N 3:1 and 10:1.
const LOD_K: f64 = 3.3;
const LOQ_K: f64 = 10.0;
const LOD_SN: f64 = 3.0;
const LOQ_SN: f64 = 10.0;
pub const ROLES: [&str; 4] = ["standard", "qc", "sample", "blank"];
/// The header of the concentrations CSV.
pub const CSV_HEAD: &str =
    "analyte,sample,role,level,signal,istd_signal,response,concentration,unit,accuracy_pct,note,state,sn,ion_ratio,ion_ratio_ref,ion_ratio_tol,ion_ratio_eu,ion_ratio_40\n";
/// What a sample absent from the standards table is: an unknown, without level or dilution.
static UNLISTED: Std = Std {
    sample: String::new(),
    analyte: String::new(),
    level: String::new(),
    conc: None,
    unit: String::new(),
    role: "sample",
    dilution: 1.0,
};

/// The response of a sample: signal, IS signal, ratio (or the signal), or the reason there is none.
type Response = (
    Option<f64>,
    Option<f64>,
    std::result::Result<f64, &'static str>,
);

/// One run: the inputs, the analytes and samples in the order met, the log and the conditions that become warnings.
struct Run<'a> {
    set: Settings,
    resp: &'a [Resp],
    stds: &'a [Std],
    analytes: Vec<&'a str>,
    samples: Vec<&'a str>,
    log: Vec<Log>,
    /// a curve failed, an unknown is out of range, a sample has no response
    warn: [bool; 3],
}

impl<'a> Run<'a> {
    fn new(
        set: Settings,
        resp: &'a [Resp],
        stds: &'a [Std],
        skipped: &[Skipped],
    ) -> Result<Run<'a>> {
        let mut analytes: Vec<&str> = Vec::new();
        let mut samples: Vec<&str> = Vec::new();
        for r in resp {
            if !analytes.contains(&r.analyte.as_str()) {
                analytes.push(&r.analyte);
            }
            if !samples.contains(&r.sample.as_str()) {
                samples.push(&r.sample);
            }
        }
        for s in stds {
            if !samples.contains(&s.sample.as_str()) {
                samples.push(&s.sample);
            }
        }
        for (a, is) in &set.istd {
            if !analytes.contains(&is.as_str()) || !(a.is_empty() || analytes.contains(&a.as_str()))
            {
                return Err(bad_param("istd", &format!("{a}|{is}")));
            }
        }
        for (a, s, _) in &set.exclude {
            if !(a == "*" || analytes.contains(&a.as_str())) || !samples.contains(&s.as_str()) {
                return Err(bad_param("exclude", &format!("{a}|{s}")));
            }
        }
        let mut run = Run {
            set,
            resp,
            stds,
            analytes,
            samples,
            log: Vec::new(),
            warn: [false; 3],
        };
        for (a, sample, line, why) in skipped {
            run.note(a, sample, "skipped", why, &format!("line {line}"));
        }
        for r in resp {
            match r.peak.as_deref() {
                Some("edge") => {
                    run.note(&r.analyte, &r.sample, "kept", "peak_at_window_edge", "edge")
                }
                Some(p) => run.note(
                    &r.analyte,
                    &r.sample,
                    "treated_as_no_response",
                    "peak_status",
                    p,
                ),
                None => {}
            }
            if let Some(v) = r.bad_snr {
                run.note(
                    &r.analyte,
                    &r.sample,
                    "snr_not_used",
                    "snr_not_positive",
                    &format!("{v}"),
                );
            }
        }
        for t in stds.iter().filter(|t| t.dilution != 1.0) {
            run.note(
                &t.analyte,
                &t.sample,
                "applied",
                "dilution",
                &format!("{}", t.dilution),
            );
        }
        for s in run.samples.clone() {
            if !stds.iter().any(|t| t.sample == s) {
                run.note("", s, "treated_as_sample", "not_in_standards", "");
            }
        }
        Ok(run)
    }

    fn note(
        &mut self,
        analyte: &str,
        sample: &str,
        choice: &'static str,
        reason: &'static str,
        note: &str,
    ) {
        self.log.push(Log {
            analyte: analyte.to_string(),
            sample: sample.to_string(),
            choice,
            reason,
            note: note.to_string(),
        });
    }

    fn istd_of(&self, a: &str) -> Option<&'a str> {
        let istd: &[(String, String)] = &self.set.istd;
        let found = istd
            .iter()
            .find(|(x, _)| x == a)
            .or_else(|| istd.iter().find(|(x, _)| x.is_empty()));
        found
            .map(|(_, s)| s.as_str())
            .filter(|s| *s != a)
            .and_then(|s| self.analytes.iter().copied().find(|x| *x == s))
    }

    fn peak(&self, a: &str, s: &str) -> Option<&'a Resp> {
        self.resp.iter().find(|r| r.analyte == a && r.sample == s)
    }

    /// The row of the standards table for this analyte and sample (an analyte-specific row before a row for every analyte).
    fn info(&self, a: &str, s: &str) -> &'a Std {
        let stds = self.stds;
        stds.iter()
            .find(|t| t.sample == s && t.analyte == a)
            .or_else(|| stds.iter().find(|t| t.sample == s && t.analyte.is_empty()))
            .unwrap_or(&UNLISTED)
    }

    /// The value state of the analyte's number in a sample and its S/N (as the responses give it, also when the peak is not used): `na` when
    /// the responses have no row for the pair (nothing was measured), `absent` when the row is not a peak (`peak` is not `ok` or `edge`), else `detected`.
    fn value(&self, a: &str, s: &str) -> (&'static str, Option<f64>) {
        match self.peak(a, s) {
            None => ("na", None),
            Some(r) => (
                if r.signal.is_some() {
                    "detected"
                } else {
                    "absent"
                },
                r.seen_snr,
            ),
        }
    }

    fn response(&self, a: &str, istd: Option<&str>, s: &str) -> Response {
        let sig = self.peak(a, s).and_then(|r| r.signal);
        let Some(is) = istd else {
            return (sig, None, sig.ok_or("no_response"));
        };
        // an internal-standard peak the user left out gives no ratio
        let isig = (self
            .peak(is, s)
            .filter(|_| self.set.user_excluded(is, s).is_none()))
        .and_then(|r| r.signal);
        let y = match (sig, isig) {
            (None, _) => Err("no_response"),
            (_, Some(i)) if i <= 0.0 => Err("no_istd"),
            (_, None) => Err("no_istd"),
            (Some(v), Some(i)) => Ok(v / i),
        };
        (sig, isig, y)
    }

    /// The one unit of the standards of an analyte.
    fn unit(&self, a: &str) -> Result<String> {
        let units: Vec<&str> = (self.samples.iter().map(|s| self.info(a, s)))
            .filter(|t| t.role == "standard")
            .map(|t| t.unit.as_str())
            .collect();
        if units.iter().any(|u| *u != units[0]) {
            return Err(Error::new("err.flow.curve.unit").with("analyte", a));
        }
        Ok(units.first().copied().unwrap_or("").to_string())
    }

    /// The standards of an analyte, each in the fit or left out with a line of the log.
    fn points(&mut self, a: &str, istd: Option<&str>) -> Vec<Point<'a>> {
        let mut points = Vec::new();
        for s in self.samples.clone() {
            let t = self.info(a, s);
            if t.role != "standard" {
                continue;
            }
            let x = t.conc.unwrap_or(0.0);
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

    /// One element of `curves` and the rows of the analyte in the CSV.
    fn curve(&mut self, o: &mut Out, csv: &mut String, a: &str) -> Result<()> {
        let istd = self.istd_of(a);
        let unit = self.unit(a)?;
        let points = self.points(a, istd);
        let used: Vec<&Point> = points.iter().filter(|p| p.out.is_none()).collect();
        let xs: Vec<f64> = used.iter().map(|p| p.x).collect();
        let ys: Vec<f64> = used.iter().filter_map(|p| p.y).collect();
        let ws: Vec<f64> = used.iter().filter_map(|p| p.w).collect();
        let fitted = fit(&xs, &ys, &ws, self.set.model, self.set.zero).map_err(|e| e.key());
        self.warn[0] |= fitted.is_err();
        let f = fitted.as_ref().ok();
        let range = self.range(a, &xs, f.is_some());
        o.raw("{\"analyte\":").str(a).raw(",\"istd\":");
        opt_str(o, istd);
        o.raw(",\"unit\":").str(&unit).raw(",\"error\":");
        opt_str(o, fitted.as_ref().err().copied());
        for (k, v) in [
            ("a", f.map(|f| f.a)),
            ("b", f.map(|f| f.b)),
            ("c", f.map(|f| f.c)),
        ] {
            o.raw(",\"").raw(k).raw("\":").opt(v);
        }
        o.raw(",\"n\":").int(used.len() as i64);
        o.raw(",\"r2\":").opt(f.and_then(|f| f.r2));
        o.raw(",\"s_yx\":").opt(f.and_then(|f| f.s_yx));
        o.raw(",\"s_w\":").opt(f.and_then(|f| f.s_w));
        o.raw(",\"range\":");
        match f {
            Some(_) => o.floats(&[range.0, range.1]),
            None => o.raw("null"),
        };
        let sn_pts: Vec<(f64, f64)> = (used.iter())
            .filter_map(|p| Some((p.x, self.peak(a, &p.std.sample)?.snr?)))
            .filter(|p| p.0 > 0.0)
            .collect();
        self.limits(o, a, f, &sn_pts);
        write_points(o, &points, f.map(|f| (f, range)));
        self.write_ratios(o, a);
        o.raw("}");
        for s in self.samples.clone() {
            self.row(csv, a, istd, s, (f, range, &points), &unit);
        }
        Ok(())
    }

    /// The row of one analyte in one sample: a standard says why it is out of the fit (its accuracy, not the range, is what it shows).
    fn row(
        &mut self,
        csv: &mut String,
        a: &str,
        istd: Option<&str>,
        s: &str,
        curve: (Option<&Fit>, (f64, f64), &[Point]),
        unit: &str,
    ) {
        let (f, range, points) = curve;
        let t = self.info(a, s);
        // a QC or sample written in another unit is still reported in the unit of the curve; a QC then has no accuracy
        let other_unit = t.role != "standard" && !t.unit.is_empty() && t.unit != unit;
        if other_unit {
            let note = format!("{} -> {unit}", t.unit);
            self.note(a, s, "reported_in_curve_unit", "unit_differs", &note);
        }
        let (sig, isig, y) = self.response(a, istd, s);
        let back = match (f, y) {
            (None, _) => Err("no_curve"),
            (_, Err(r)) => Err(r),
            (Some(f), Ok(y)) => f.inverse_on(y, range.0, range.1).ok_or("no_root"),
        };
        let left_out = points
            .iter()
            .find(|p| p.std.sample == s)
            .and_then(|p| p.out);
        // a QC or unknown the user left out (even with no standards row): the number stays, the note and the log say it
        let why = self.set.user_excluded(a, s);
        let why = why.filter(|_| t.role != "standard");
        if let Some(why) = &why {
            self.note(a, s, "excluded", "excluded_by_user", why);
        }
        // two concentrations match (the vertex of a quadratic lies in the range): the value stays, the note and the log say it
        let both = (f.zip(y.ok())).filter(|_| back.is_ok() && t.role != "standard");
        let both = both.and_then(|(f, y)| f.both_roots_in(y, range.0, range.1));
        if let Some((x1, x2)) = both {
            self.note(a, s, "kept", "ambiguous_root", &format!("{x1} | {x2}"));
        }
        let note = match back {
            Err(r) => r,
            Ok(_) if why.is_some() => "excluded_by_user",
            Ok(_) if both.is_some() => "ambiguous_root",
            Ok(_) if t.role == "standard" => left_out.unwrap_or("ok"),
            Ok(b) if b < range.0 => "below_range",
            Ok(b) if b > range.1 => "above_range",
            Ok(_) => "ok",
        };
        self.warn[1] |= note.ends_with("_range") && t.role != "standard";
        self.warn[2] |= matches!(note, "no_response" | "no_istd" | "no_root");
        let conc = back.ok().map(|b| b * t.dilution);
        let acc = (back.ok())
            .zip(
                t.conc
                    .filter(|c| *c > 0.0 && t.role != "sample" && !other_unit),
            )
            .map(|(b, n)| accuracy(b, n));
        let cells = [
            quoted(a),
            quoted(s),
            t.role.to_string(),
            quoted(&t.level),
            opt_csv(sig),
            opt_csv(isig),
        ];
        let more = [opt_csv(y.ok()), opt_csv(conc), quoted(unit), opt_csv(acc)];
        for c in cells.iter().chain(&more) {
            csv.push_str(c);
            csv.push(',');
        }
        // a measured number under the range of the curve is `below_loq` (the lowest calibrator is the LLOQ); the peak's S/N is the evidence
        let (state, sn) = self.value(a, s);
        let state = under_loq(state, note == "below_range");
        csv.push_str(note);
        csv.push(',');
        csv.push_str(state);
        csv.push(',');
        csv.push_str(&opt_csv(sn));
        self.ratio(a, s).csv(csv);
        csv.push('\n');
    }
}

/// The `calibration/1` JSON, the concentrations CSV and the `warn.flow.curve.*` keys of the conditions met.
pub fn curve_text(
    params: &[(String, Value)],
    responses: &[u8],
    standards: &[u8],
) -> Result<(String, String, Vec<String>)> {
    let mut set = settings(params)?;
    let (resp, skipped) = parse_responses(responses, (set.by_height, set.auto_area), set.states)?;
    let (stds, missing) = standards_of(standards, &resp)?;
    // Only the historical pipe syntax allowed padding. Exact sample names win.
    if params
        .iter()
        .any(|(k, v)| k == "exclude" && v.str().is_some_and(|s| !s.is_empty()))
    {
        for (_, sample, _) in &mut set.exclude {
            if !resp.iter().any(|r| r.sample == *sample)
                && !stds.iter().any(|s| s.sample == *sample)
            {
                *sample = sample.trim().to_owned();
            }
        }
    }
    let mut run = Run::new(set, &resp, &stds, &skipped)?;
    for s in missing {
        run.note("", &s, "treated_as_sample", "missing_concentration", "");
    }
    let mut o = Out::default();
    let model = ["quadratic", "linear"][(run.set.model == Model::Linear) as usize];
    o.raw(&run.set.head_json());
    o.raw(",\"model\":")
        .str(model)
        .raw(",\"weight\":")
        .str(run.set.weight.name());
    o.raw(",\"zero\":")
        .raw(if run.set.zero { "true" } else { "false" })
        .raw(",\"curves\":[");
    let mut csv = String::from(CSV_HEAD);
    let is_names: Vec<String> = run.set.istd.iter().map(|(_, s)| s.clone()).collect();
    let mut first = true;
    for a in run.analytes.clone() {
        if is_names.iter().any(|n| n == a) {
            run.log_is(a);
            continue;
        }
        if !first {
            o.raw(",");
        }
        first = false;
        run.curve(&mut o, &mut csv, a)?;
    }
    o.raw("],\"log\":");
    write_log(&mut o, &run.log);
    o.raw("}\n");
    Ok((o.0, csv, warnings(&run)))
}

fn warnings(run: &Run<'_>) -> Vec<String> {
    let excluded = run.log.iter().any(|l| l.choice == "excluded");
    let unlisted = run.log.iter().any(|l| l.reason == "not_in_standards");
    let reason = |r: &str| run.log.iter().any(|l| l.reason == r);
    let not_positive = reason("response_not_positive");
    let (edge, unit) = (reason("peak_at_window_edge"), reason("unit_differs"));
    let keys = [
        "warn.flow.curve.failed",
        "warn.flow.curve.excluded",
        "warn.flow.curve.range",
        "warn.flow.curve.noResponse",
        "warn.flow.curve.unlisted",
        "warn.flow.curve.missingConcentration",
        "warn.flow.curve.notPositive",
        "warn.flow.curve.edge",
        "warn.flow.curve.unit",
        "warn.flow.curve.ambiguous",
        "warn.flow.curve.unmatched",
    ];
    let on = [
        run.warn[0],
        excluded,
        run.warn[1],
        run.warn[2],
        unlisted,
        reason("missing_concentration"),
        not_positive,
        edge,
        unit,
        reason("ambiguous_root"),
        reason("unmatched_peak"),
    ];
    keys.iter()
        .zip(on)
        .filter(|(_, on)| *on)
        .map(|(k, _)| k.to_string())
        .collect()
}

#[cfg(test)]
#[path = "curve_area_tests.rs"]
mod area_tests;
#[cfg(test)]
#[path = "curve_guard_tests.rs"]
mod guard_tests;
#[path = "curve_limits.rs"]
mod limits_of_run;
#[cfg(test)]
#[path = "curve_state_tests.rs"]
mod state_tests;
#[cfg(test)]
#[path = "curve_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "curve_ratio_tests.rs"]
mod ratio_tests;
