//! The texts of `quant.targets`: the long table (one row per file and target, flags `;`-joined, `ok` when none), the log
//! (`quant-targets-log/1`: parameters, the offset of every file and polarity with its evidence, the automatic choices, the warnings) and the plan.

use mzlab_core::csv_out::csv_cell;
use mzlab_core::ion_judge::{Judged, IONRATIO_HEAD};
use mzlab_core::json::Out;

use super::filelog::FileLog;
use super::gates;
use super::ions::HEADER_IONS;
use super::params::{Params, RtRef};
use super::ratio;
use super::replicates;
use super::rtref::RtShift;
use super::run::{Choice, Row};
use super::targets::{Ion, Role, Target};

/// The judged ion ratios of the rows and the quantifier of each target.
type Ratios<'a> = (&'a [Judged], &'a [Option<usize>]);

pub const HEADER: &str = "file,id,area,height,sn,rt,flag,state,points,shape,start_rt,end_rt,peaks_in_window,smooth_half,mz_offset_da";
/// The extra last column when `rt_ref` is on: the minutes the window of that row was moved in its file (`rt` stays the measured apex).
pub const HEADER_RT: &str = "rt_shift_min";

fn pol_text(p: Option<i8>) -> &'static str {
    match p {
        Some(1) => "+",
        Some(_) => "-",
        None => "any",
    }
}

/// The log key of the reference choice of a polarity group.
pub(crate) fn pol_key(p: Option<i8>) -> &'static str {
    match p {
        Some(1) => "offset_reference.+",
        Some(_) => "offset_reference.-",
        None => "offset_reference.any",
    }
}

/// The cells of the peak of a row: area, height, S/N and apex, then points, shape and edges; all empty without a peak.
fn hit_cells(r: &Row) -> (String, String) {
    match &r.hit {
        Some(h) => (
            [h.area, h.height, h.sn, h.rt]
                .map(|v| format!("{v}"))
                .join(","),
            [
                h.points.to_string(),
                format!("{}", h.shape),
                format!("{}", h.start_rt),
                format!("{}", h.end_rt),
            ]
            .join(","),
        ),
        None => (",,,".to_string(), ",,,".to_string()),
    }
}

/// The header line of the table with the columns of the switches on.
fn head((rt_on, ions_on, rep_on): (bool, bool, bool), ratios: bool, ppm: bool) -> String {
    let mut s = HEADER.to_string();
    for (on, columns) in [
        (rt_on, HEADER_RT),
        (ions_on, HEADER_IONS),
        (rep_on, replicates::HEADER),
    ] {
        if on {
            s.push(',');
            s.push_str(columns);
        }
    }
    if ratios {
        s.push_str(IONRATIO_HEAD);
        s.push_str(",quantifier");
    }
    if ppm {
        s.push_str(",window_ppm");
    }
    s.push('\n');
    s
}

pub(crate) fn table(
    rows: &[Row],
    names: &[String],
    targets: &[Target],
    (rt_on, ions_on, rep_on): (bool, bool, bool),
    ratios: Option<Ratios>,
    windows: &[Option<f64>],
) -> String {
    // the ppm half window of each file, when one was read in ppm
    let ppm = windows.iter().any(|w| w.is_some());
    let mut s = String::with_capacity(64 * (rows.len() + 1));
    s.push_str(&head((rt_on, ions_on, rep_on), ratios.is_some(), ppm));
    for (i, r) in rows.iter().enumerate() {
        let flag = if r.flags.is_empty() {
            "ok".to_string()
        } else {
            r.flags.join(";")
        };
        let (nums, points) = hit_cells(r);
        s.push_str(&format!(
            "{},{},{},{},{},{},{},{},{}{}{}{}{}{}\n",
            csv_cell(&names[r.file], ','),
            csv_cell(&targets[r.target].id, ','),
            nums,
            flag,
            r.state(),
            points,
            r.peaks,
            r.half,
            r.offset,
            if rt_on {
                format!(",{}", r.rt_shift)
            } else {
                String::new()
            },
            r.ions.as_ref().map_or(String::new(), |i| i.csv()),
            if rep_on {
                format!(",{}", replicates::cells(&r.rep))
            } else {
                String::new()
            },
            ratios.map_or(String::new(), |(judged, pairs)| {
                let q = pairs[r.target].map_or(String::new(), |q| csv_cell(&targets[q].id, ','));
                format!("{},{q}", judged[i].cells())
            }),
            match windows[r.file] {
                Some(q) => format!(",{q}"),
                None if ppm => ",".to_string(),
                None => String::new(),
            }
        ));
    }
    s
}

/// `in_ppm`: no `da` was given and a file was read in ppm, so `da` is `null` (automatic); the ppm of each file is its `window_ppm`.
fn params_json(o: &mut Out, p: &Params, in_ppm: bool) {
    if in_ppm {
        o.raw("{\"da\":null");
    } else {
        o.raw("{\"da\":").num(p.da);
    }
    o.raw(",\"min_sn\":").num(p.min_sn);
    o.raw(",\"min_points\":").int(p.min_points as i64);
    o.raw(",\"min_shape\":").num(p.min_shape);
    o.raw(",\"min_half\":").int(p.min_half as i64);
    o.raw(",\"max_fwhm\":").num(p.max_fwhm);
    o.raw(",\"max_asym\":").num(p.max_asym);
    o.raw(",\"offset\":").str(&p.offset_text());
    o.raw(",\"blank_pattern\":").str(&p.blank_pattern);
    if !p.standards.is_empty() {
        o.raw(",\"standards\":").str(&p.standards);
    }
    o.raw(",\"ms_level\":").int(p.ms_level as i64);
    o.raw(",\"smooth_half\":").int(p.smooth_half as i64);
    o.raw(",\"valley\":").num(p.valley_pct);
    if p.rt_ref != RtRef::Off {
        o.raw(",\"rt_ref\":").str(&p.rt_ref_text);
        o.raw(",\"rt_span\":").num(p.rt_span);
    }
    if p.ions {
        o.raw(",\"ions\":true,\"scan_type\":")
            .str(p.scan_type.map_or("auto", |k| k.name()));
        let f = &p.facts;
        for (k, v) in [
            ("fill_ms", f.fill_ms),
            ("dwell_ms", f.dwell_ms),
            ("scan_s", f.scan_s),
            ("step_da", f.step_da),
            ("mass_lo", f.mass_lo),
            ("mass_hi", f.mass_hi),
        ] {
            o.raw(",\"").raw(k).raw("\":");
            match v {
                Some(v) => o.num(v),
                None => o.raw("null"),
            };
        }
    }
    if p.replicates {
        o.raw(",\"replicates\":true,\"replicate_groups\":")
            .str(&p.replicate_groups);
    }
    o.raw("}");
}

/// The evidence of every row that is not `detected`: a peak that missed a check (state `forced`) with each check, its value and its limit, so a
/// threshold can be judged from the log without rerunning, and a row with no peak with its reason (`no_peak`, state `absent`, or `no_scans`, state `na`) and
/// no checks. The detected rows are summarized per file (`detected_min`); their numbers are in the table.
fn decisions(o: &mut Out, p: &Params, rows: &[Row], names: &[String], targets: &[Target]) {
    o.raw("[");
    let mut first = true;
    for r in rows.iter().filter(|r| r.state() != "detected") {
        o.raw(if first { "{\"file\":" } else { ",{\"file\":" })
            .str(&names[r.file]);
        first = false;
        o.raw(",\"id\":").str(&targets[r.target].id);
        o.raw(",\"state\":").str(r.state());
        o.raw(",\"flag\":").str(&r.flags.join(";"));
        o.raw(",\"checks\":[");
        let checks = r
            .hit
            .as_ref()
            .map(|h| gates::checks(h, p))
            .unwrap_or_default();
        for (i, c) in checks.iter().enumerate() {
            o.raw(if i > 0 { ",{\"name\":" } else { "{\"name\":" })
                .str(c.name);
            o.raw(",\"value\":");
            match c.value {
                Some(v) => o.num(v),
                None => o.raw("null"),
            };
            o.raw(",\"limit\":");
            match c.limit {
                Some(l) => o.num(l),
                None => o.raw("null"),
            };
            o.raw(",\"op\":").str(if c.min { ">=" } else { "<=" });
            o.raw(",\"pass\":")
                .raw(if c.pass { "true}" } else { "false}" });
        }
        o.raw("]}");
    }
    o.raw("]");
}

/// The evidence of the internal reference in one file: where it was looked for, where it was found, the shift applied and why.
fn rt_json(o: &mut Out, r: &RtShift) {
    o.raw(",\"rt_ref\":{\"reference\":").str(&r.reference);
    o.raw(",\"expected_rt\":").num(r.expected);
    o.raw(",\"apex_rt\":");
    match r.apex {
        Some(a) => o.num(a),
        None => o.raw("null"),
    };
    o.raw(",\"sn\":");
    match r.sn {
        Some(a) => o.num(a),
        None => o.raw("null"),
    };
    o.raw(",\"search\":[")
        .num(r.search.0)
        .raw(",")
        .num(r.search.1);
    o.raw("],\"peaks_in_search\":").int(r.peaks as i64);
    o.raw(",\"runner_up\":");
    match r.runner_up {
        Some((rt, ratio, _)) => o
            .raw("{\"apex_rt\":")
            .num(rt)
            .raw(",\"height_ratio\":")
            .num(ratio)
            .raw("}"),
        None => o.raw("null"),
    };
    o.raw(",\"shift_min\":").num(r.shift);
    o.raw(",\"status\":").str(r.status).raw("}");
}

/// The members of one file of the log after its name: blank flag, offsets per polarity, detection minima, the RT shift and the ion scales.
fn file_json(o: &mut Out, p: &Params, f: &FileLog) {
    o.raw(",\"blank\":")
        .raw(if f.blank { "true" } else { "false" });
    if let Some(q) = f.window_ppm {
        o.raw(",\"window_ppm\":").num(q);
    }
    o.raw(",\"offsets\":[");
    for (j, g) in f.offsets.iter().enumerate() {
        o.raw(if j > 0 { "," } else { "" })
            .raw("{\"polarity\":")
            .str(pol_text(g.polarity));
        o.raw(",\"mz_offset_da\":").num(g.offset.da);
        o.raw(",\"reference\":");
        match &g.reference {
            Some(r) => o.str(r),
            None => o.raw("null"),
        };
        o.raw(",\"evidence\":")
            .raw(&g.offset.evidence_json())
            .raw("}");
    }
    o.raw("],\"detected\":").int(f.detected as i64);
    o.raw(",\"forced\":").int(f.forced as i64);
    o.raw(",\"detected_min\":");
    match (&f.min_sn, &f.min_half) {
        (Some((sn_id, sn)), Some((half_id, half))) => {
            o.raw("{\"sn\":").num(*sn).raw(",\"sn_id\":").str(sn_id);
            o.raw(",\"half_pts\":").int(*half as i64);
            o.raw(",\"half_pts_id\":").str(half_id).raw("}");
        }
        _ => {
            o.raw("null");
        }
    }
    if let Some(r) = &f.rt {
        rt_json(o, r);
    }
    if p.ions {
        o.raw(",\"ion_scale\":[");
        for (j, (pol, s)) in f.scales.iter().enumerate() {
            o.raw(if j > 0 { "," } else { "" })
                .raw("{\"polarity\":")
                .str(pol_text(*pol))
                .raw(",")
                .raw(&s.members())
                .raw("}");
        }
        o.raw("]");
    }
}

pub(crate) fn log(
    p: &Params,
    files: &[FileLog],
    (choices, warnings): (&[Choice], &[String]),
    rows: &[Row],
    names: &[String],
    targets: &[Target],
    reps: Option<&str>,
) -> String {
    let mut o = Out::default();
    o.raw("{\"schema\":\"quant-targets-log/1\",\"params\":");
    params_json(&mut o, p, files.iter().any(|f| f.window_ppm.is_some()));
    o.raw(",\"files\":[");
    for (i, f) in files.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" })
            .raw("{\"file\":")
            .str(&f.name);
        file_json(&mut o, p, f);
        o.raw("}");
    }
    o.raw("],\"choices\":[");
    for (i, c) in choices.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" })
            .raw("{\"key\":")
            .str(c.key);
        o.raw(",\"value\":")
            .str(&c.value)
            .raw(",\"reason\":")
            .str(&c.reason)
            .raw("}");
    }
    o.raw("],\"decisions\":");
    decisions(&mut o, p, rows, names, targets);
    if let Some(r) = reps {
        o.raw(",\"replicates\":").raw(r);
    }
    o.raw(",\"warnings\":");
    o.strs(warnings);
    o.raw("}");
    o.0
}

pub(crate) fn plan(p: &Params, names: &[String], targets: &[Target]) -> String {
    let mut o = Out::default();
    o.raw("{\"schema\":\"quant-targets-plan/1\",\"params\":");
    params_json(&mut o, p, false);
    o.raw(",\"files\":[");
    for (i, n) in names.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" }).raw("{\"file\":").str(n);
        o.raw(",\"blank\":")
            .raw(if p.is_blank(n) { "true" } else { "false" });
        if !p.standards.is_empty() {
            let standard = p.is_standard(n);
            o.raw(",\"standard\":")
                .raw(if standard { "true" } else { "false" });
        }
        o.raw("}");
    }
    o.raw("],\"targets\":[");
    for (i, t) in targets.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" })
            .raw("{\"id\":")
            .str(&t.id);
        o.raw(",\"mz\":")
            .num(t.mz)
            .raw(",\"rt_min\":")
            .num(t.rt_min)
            .raw(",\"rt_max\":")
            .num(t.rt_max);
        o.raw(",\"polarity\":").str(pol_text(t.polarity));
        o.raw(",\"role\":").str(if t.role == Role::Reference {
            "reference"
        } else {
            "target"
        });
        if let Some(ion) = t.ion {
            let word = match ion {
                Ion::Quantifier => "quantifier",
                Ion::Qualifier => "qualifier",
            };
            o.raw(",\"compound\":").str(&t.compound);
            o.raw(",\"ion\":").str(word);
        }
        if let Some(p) = t.precursor {
            o.raw(",\"precursor\":").num(p);
        }
        o.raw("}");
    }
    o.raw("],\"rows\":")
        .int((names.len() * targets.len()) as i64)
        .raw("}");
    o.0
}

/// The rows and the log of a run as `quant-targets/1`: one object per row with the header names as keys, built from the rows themselves (not
/// from the CSV, so a file name or an id is written as it is), numbers written as in the table, empty cells `null`.
pub(crate) fn json(
    rows: &[Row],
    names: &[String],
    targets: &[Target],
    log: &str,
    rt_on: bool,
    ions_on: bool,
    ratios: Option<Ratios>,
) -> String {
    let mut o = Out::default();
    o.raw("{\"schema\":\"quant-targets/1\",\"rows\":[");
    for (i, r) in rows.iter().enumerate() {
        o.raw(if i > 0 { ",{\"file\":" } else { "{\"file\":" })
            .str(&names[r.file]);
        o.raw(",\"id\":").str(&targets[r.target].id);
        let h = r.hit.as_ref();
        let nums: [(&str, Option<String>); 4] = [
            ("area", h.map(|h| format!("{}", h.area))),
            ("height", h.map(|h| format!("{}", h.height))),
            ("sn", h.map(|h| format!("{}", h.sn))),
            ("rt", h.map(|h| format!("{}", h.rt))),
        ];
        for (k, v) in &nums {
            o.raw(",")
                .str(k)
                .raw(":")
                .raw(v.as_deref().unwrap_or("null"));
        }
        let flag = if r.flags.is_empty() {
            "ok".to_string()
        } else {
            r.flags.join(";")
        };
        o.raw(",\"flag\":")
            .str(&flag)
            .raw(",\"state\":")
            .str(r.state());
        let rest: [(&str, Option<String>); 4] = [
            ("points", h.map(|h| h.points.to_string())),
            ("shape", h.map(|h| format!("{}", h.shape))),
            ("start_rt", h.map(|h| format!("{}", h.start_rt))),
            ("end_rt", h.map(|h| format!("{}", h.end_rt))),
        ];
        for (k, v) in &rest {
            o.raw(",")
                .str(k)
                .raw(":")
                .raw(v.as_deref().unwrap_or("null"));
        }
        o.raw(",\"peaks_in_window\":").raw(&r.peaks.to_string());
        o.raw(",\"smooth_half\":").raw(&r.half.to_string());
        o.raw(",\"mz_offset_da\":").raw(&format!("{}", r.offset));
        if rt_on {
            o.raw(",\"rt_shift_min\":").raw(&format!("{}", r.rt_shift));
        }
        if let (true, Some(x)) = (ions_on, &r.ions) {
            x.json(&mut o);
        }
        if let Some((judged, pairs)) = ratios {
            ratio::json(&mut o, &judged[i]);
            o.raw(",\"quantifier\":");
            match pairs[r.target] {
                Some(q) => o.str(&targets[q].id),
                None => o.raw("null"),
            };
        }
        o.raw("}");
    }
    o.raw("],\"log\":")
        .raw(if log.is_empty() { "null" } else { log })
        .raw("}");
    o.0
}
