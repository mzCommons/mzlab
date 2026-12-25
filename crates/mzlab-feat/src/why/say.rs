//! The sentences of `why-missing/1` and its JSON. A sentence is short, with the number that decided and its limit; the page shows it as it is.

use mzlab_core::json::Out;

use super::{Docs, Peak, Query, Signal, Verdict};
use crate::aligned::Aligned;
use crate::filters::Rule;
use crate::filters_blank::{self as fb, BlankOpts};
use crate::norm::{decides, measured};
use crate::qc_rsd::{cv_percent, qc_files};
use crate::samples::Sample;

fn at(q: &Query) -> String {
    format!("m/z {:.4} (±{} ppm)", q.mz, q.ppm)
}

pub(super) fn no_signal(q: &Query, files: usize) -> Verdict {
    let place = if files == 1 {
        "the file".to_string()
    } else {
        format!("the {files} files")
    };
    Verdict {
        case: "no_signal",
        message: format!("No signal at {} in {place}.", at(q)),
        ..Verdict::default()
    }
}

pub(super) fn below(
    q: &Query,
    file: &str,
    s: Signal,
    limit: f64,
    setting: (&'static str, &'static str),
    what: &str,
) -> Verdict {
    Verdict {
        case: "below_floor",
        message: format!(
            "The signal at {} is there but small: {:.0} at {:.2} min in {file}, under the {what} {:.0}.",
            at(q), s.height, s.rt, limit
        ),
        file: Some(file.into()),
        value: Some(s.height),
        limit: Some(limit),
        setting: Some(setting),
        ..Verdict::default()
    }
}

pub(super) fn not_a_peak(q: &Query, file: &str, s: Signal) -> Verdict {
    Verdict {
        case: "not_a_peak",
        message: format!(
            "The signal at {} reaches {:.0} at {:.2} min in {file}, but the detection did not take it for a peak.",
            at(q), s.height, s.rt
        ),
        file: Some(file.into()),
        value: Some(s.height),
        ..Verdict::default()
    }
}

pub(super) fn not_aligned(q: &Query, file: &str, p: Peak, files: usize) -> Verdict {
    let in_files = if files == 1 {
        "1 file".to_string()
    } else {
        format!("{files} files")
    };
    Verdict {
        case: "not_aligned",
        message: format!(
            "The detection found a peak at {} in {in_files} ({:.0} at {:.2} min in {file}), but the table has no row for it.",
            at(q), p.height, p.rt
        ),
        file: Some(file.into()),
        value: Some(p.height),
        ..Verdict::default()
    }
}

pub(super) fn member(group: u32, role: &str, ion: (f64, f64), head: (f64, f64)) -> Verdict {
    let word = role.replace('_', "-");
    Verdict {
        case: "other_group",
        message: format!(
            "m/z {:.4} is the {word} ion of row {group} (m/z {:.4}, {:.2} min), not a row of its own.",
            ion.0, head.0, head.1
        ),
        group_row: Some(group),
        ..Verdict::default()
    }
}

pub(super) fn present(id: u32) -> Verdict {
    Verdict {
        case: "present",
        message: format!("It is row {id} of the table, and no filter hides it."),
        row: Some(id),
        ..Verdict::default()
    }
}

fn hidden(
    id: u32,
    what: String,
    v: Option<f64>,
    limit: Option<f64>,
    s: Option<(&'static str, &'static str)>,
) -> Verdict {
    Verdict {
        case: "filtered",
        message: format!("Row {id} is in the table but a filter hides it: {what}."),
        row: Some(id),
        value: v,
        limit,
        setting: s,
        ..Verdict::default()
    }
}

pub(super) fn filtered_unknown(id: u32) -> Verdict {
    hidden(
        id,
        "the filter of the run left it out and the run did not keep which rule".into(),
        None,
        None,
        None,
    )
}

pub(super) fn control(id: u32, ratio: f64) -> Verdict {
    let what = format!("it is nearly as strong in the control files as in the treated files (the products need {ratio}:1)");
    hidden(id, what, None, Some(ratio), None)
}

pub(super) fn fragment(id: u32) -> Verdict {
    hidden(
        id,
        "it follows another ion at a constant ratio, so it is a fragment made in the source".into(),
        None,
        None,
        None,
    )
}

/// Whether the plan has a hypothesis at this m/z (`None`: the run has no hypotheses).
pub(super) fn planned(docs: &Docs, mz: f64) -> Option<bool> {
    let near = |m: f64| (m - mz).abs() <= mz * 5e-6;
    if docs.parent_mz.is_some_and(near) {
        return Some(true);
    }
    let list = docs.hypotheses.as_ref()?.get("hypotheses")?;
    Some(
        list.arr()
            .iter()
            .any(|h| h.get("mz").and_then(|v| v.f64()).is_some_and(near)),
    )
}

pub(super) fn unexplained(
    id: u32,
    best: Option<f64>,
    threshold: f64,
    planned: Option<bool>,
) -> Verdict {
    let message = match (best, planned) {
        (Some(b), _) => format!(
            "Row {id} is in the table but it is not a candidate product: its best score is {b:.1} and the threshold is {threshold:.1}."
        ),
        (None, Some(false)) => format!(
            "Row {id} is in the table but it is not a candidate product: no reaction of the plan gives this mass, so the plan did not look for it."
        ),
        (None, _) => format!("Row {id} is in the table but it is not a candidate product: no formula of the parent explains it."),
    };
    Verdict {
        case: "not_candidate",
        message,
        row: Some(id),
        value: best,
        limit: best.map(|_| threshold),
        ..Verdict::default()
    }
}

/// The plan did not look for the mass either: said after the first step where the signal stops.
pub(super) fn plan_note(v: &mut Verdict, docs: &Docs, mz: f64) {
    let early = ["no_signal", "below_floor", "not_a_peak", "not_aligned"];
    if early.contains(&v.case) && planned(docs, mz) == Some(false) {
        v.message
            .push_str(" The plan did not look for this mass either.");
    }
}

fn blank_text(
    t: &Aligned,
    samples: &[Sample],
    r: usize,
    fold: f64,
    o: &BlankOpts,
) -> (String, Option<f64>) {
    let blank: Vec<usize> = (0..samples.len())
        .filter(|&k| samples[k].kind == "blank")
        .collect();
    let level = fb::blank_level(t, None, o, r, &blank).unwrap_or(0.0);
    let top = (0..t.n_files)
        .filter(|&k| decides(&samples[k]))
        .filter_map(|k| measured(t, r, k))
        .fold(0.0, f64::max);
    if level > 0.0 {
        let ratio = top / level;
        let text = format!(
            "its largest area is {ratio:.1} times the blank and the blank rule asks for {fold}"
        );
        return (text, Some(ratio));
    }
    (
        format!("the blank shows it and the blank rule asks for {fold} times the blank"),
        None,
    )
}

fn qc_text(
    t: &Aligned,
    samples: &[Sample],
    r: usize,
    max: f64,
    min_files: usize,
) -> (String, Option<f64>) {
    let qc = qc_files(samples);
    let areas: Vec<f64> = qc.iter().filter_map(|&k| measured(t, r, k)).collect();
    match cv_percent(&areas).filter(|_| areas.len() >= min_files.max(2)) {
        Some(cv) => (
            format!("its area varies {cv:.0}% over the QC files and the limit is {max}%"),
            Some(cv),
        ),
        None => (
            format!(
                "it has a peak in {} of the {} QC files and the rule needs {}",
                areas.len(),
                qc.len(),
                min_files.max(2)
            ),
            Some(areas.len() as f64),
        ),
    }
}

/// The sentence of the rule that rejects a row, with its value and its limit.
pub(super) fn rule(t: &Aligned, samples: &[Sample], r: usize, id: u32, rule: &Rule) -> Verdict {
    let st = |p| Some(("flt", p));
    let top = || {
        (0..t.n_files)
            .filter(|&k| decides(&samples[k]))
            .filter_map(|k| measured(t, r, k))
            .fold(0.0, f64::max)
    };
    let (what, value, limit, setting) = match rule {
        Rule::Blank(f) => {
            let (w, v) = blank_text(t, samples, r, *f, &BlankOpts::default());
            (w, v, Some(*f), st("blank_ratio"))
        }
        Rule::BlankWith(f, o) => {
            let (w, v) = blank_text(t, samples, r, *f, o);
            (w, v, Some(*f), st("blank_ratio"))
        }
        Rule::QcCv(m, n) | Rule::QcCvZero(m, n) => {
            let (w, v) = qc_text(t, samples, r, *m, *n);
            (w, v, Some(*m), st("qc_cv_max"))
        }
        Rule::MinDetected(n) => {
            let seen = (0..t.n_files)
                .filter(|&k| decides(&samples[k]) && measured(t, r, k).is_some())
                .count() as f64;
            (
                format!("it has a peak in {seen} files and the rule needs {n}"),
                Some(seen),
                Some(*n as f64),
                st("min_detected"),
            )
        }
        Rule::MinArea(x) => (
            format!("its largest area is {:.0}, under the minimum {x:.0}", top()),
            Some(top()),
            Some(*x),
            st("min_area"),
        ),
        Rule::MinHeight(x) => (
            format!("its peak is lower than the minimum height {x:.0}"),
            None,
            Some(*x),
            st("min_height"),
        ),
        Rule::Mz(a, b) => (
            format!("its m/z {:.4} is outside {a}-{b}", t.mz[r]),
            Some(t.mz[r]),
            None,
            None,
        ),
        Rule::Rt(a, b) => (
            format!("its time {:.2} min is outside {a}-{b} min", t.rt[r]),
            Some(t.rt[r]),
            None,
            None,
        ),
        Rule::Ms2 => ("it has no MS2 linked".to_string(), None, None, None),
        Rule::MinReplicates(f) => (
            "it is not seen in enough replicates".to_string(),
            None,
            Some(*f),
            st("min_replicate_fraction"),
        ),
        Rule::Duplicates(..) => (
            "a stronger row has the same m/z and time".to_string(),
            None,
            None,
            None,
        ),
        Rule::BroadBlank(f) => (
            "its peak is broad and the blank has as much".to_string(),
            None,
            Some(*f),
            None,
        ),
        Rule::Tag(w, _) => (format!("the tag {w} decides"), None, None, None),
    };
    hidden(id, what, value, limit, setting)
}

/// The `why-missing/1` document.
pub(super) fn json(q: &Query, files: usize, docs: &Docs, v: &Verdict) -> String {
    let mut o = Out::default();
    let id = |o: &mut Out, k: &str, x: Option<u32>| {
        o.raw(",\"").raw(k).raw("\":");
        match x {
            Some(n) => o.int(i64::from(n)),
            None => o.raw("null"),
        };
    };
    o.raw("{\"schema\":\"")
        .raw(super::SCHEMA)
        .raw("\",\"query\":{\"mz\":")
        .num(q.mz)
        .raw(",\"ppm\":")
        .num(q.ppm);
    o.raw(",\"rt\":")
        .opt(q.rt)
        .raw("},\"files\":")
        .int(files as i64);
    o.raw(",\"case\":")
        .str(v.case)
        .raw(",\"message\":")
        .str(&v.message);
    id(&mut o, "row", v.row);
    id(&mut o, "group_row", v.group_row);
    o.raw(",\"file\":");
    match &v.file {
        Some(f) => o.str(f),
        None => o.raw("null"),
    };
    o.raw(",\"value\":")
        .opt(v.value)
        .raw(",\"limit\":")
        .opt(v.limit)
        .raw(",\"setting\":");
    match v.setting {
        Some((s, p)) => o
            .raw("{\"step\":")
            .str(s)
            .raw(",\"param\":")
            .str(p)
            .raw("}"),
        None => o.raw("null"),
    };
    o.raw(",\"planned\":");
    match planned(docs, q.mz) {
        Some(b) => o.raw(if b { "true" } else { "false" }),
        None => o.raw("null"),
    };
    o.raw(",\"missing\":[");
    for (i, m) in v.missing.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" }).str(m);
    }
    o.raw("]}");
    o.0
}
