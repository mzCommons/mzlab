//! The sentences of `why-missing/1` and its JSON. A sentence is short, with the number that decided and its limit; the page shows it as it is.

use crate::tp_block::Background;
use mzlab_core::json::Out;

use super::{Docs, Peak, Query, Signal, Verdict};
use crate::aligned::{Aligned, CELL_DETECTED};
use crate::filters::Rule;
use crate::filters_blank::{self as fb, BlankOpts};
use crate::norm::{decides, measured};
use crate::qc_rsd::{cv_percent, qc_files};
use crate::samples::Sample;

fn at(q: &Query) -> String {
    match q.da {
        Some(da) => format!("m/z {:.2} (±{da} Da)", q.mz),
        None => format!("m/z {:.4} (±{} ppm)", q.mz, q.ppm),
    }
}

fn files_of(n: usize) -> String {
    format!("{n} file{}", if n == 1 { "" } else { "s" })
}

/// What the run did not keep. A run of transitions (SRM) has no index and no detection: it measured only its precursors.
pub(super) fn undecided(q: &Query, missing: Vec<&'static str>, transitions: bool) -> Verdict {
    let message = if transitions {
        format!(
            "The run reads transitions, and none has its precursor at {}.",
            at(q)
        )
    } else {
        let what = if missing.len() > 1 {
            "the index and the detections"
        } else if missing == ["index"] {
            "the index"
        } else {
            "the detections"
        };
        format!(
            "No row at {}. The run did not keep {what} of its files, so the reason is not known.",
            at(q)
        )
    };
    Verdict {
        case: "undecided",
        message,
        missing,
        ..Verdict::default()
    }
}

/// An intensity: whole counts, and three digits for the instruments that write small numbers.
fn counts(x: f64) -> String {
    if x >= 100.0 || x <= 0.0 {
        return format!("{x:.0}");
    }
    let digits = (2.0 - libm::log10(x).floor()).max(0.0) as usize;
    format!("{x:.digits$}")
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
            "The signal at {} is there but small: {} at {:.2} min in {file}, under the {what} {}.",
            at(q),
            counts(s.height),
            s.rt,
            counts(limit)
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
            "The signal at {} reaches {} at {:.2} min in {file}, but the detection did not take it for a peak.",
            at(q), counts(s.height), s.rt
        ),
        file: Some(file.into()),
        value: Some(s.height),
        ..Verdict::default()
    }
}

/// `row`: the id, m/z and time of the nearest row of the table.
pub(super) fn not_aligned(
    q: &Query,
    file: &str,
    p: Peak,
    files: usize,
    row: Option<(u32, f64, f64)>,
) -> Verdict {
    let in_files = files_of(files);
    let why = match row {
        _ if p.lobe => {
            ": it is a side lobe of a much stronger ion, and the alignment leaves those out"
                .to_string()
        }
        Some((id, mz, rt)) if q.da.is_some() => {
            format!(". The nearest row is row {id} (m/z {mz:.2}, {rt:.2} min)")
        }
        Some((id, mz, rt)) => format!(". The nearest row is row {id} (m/z {mz:.4}, {rt:.2} min)"),
        None => String::new(),
    };
    Verdict {
        case: "not_aligned",
        message: format!(
            "The detection found a peak at {} in {in_files} ({} at {:.2} min in {file}), but the table has no row for it{why}.",
            at(q), counts(p.height), p.rt
        ),
        row: row.filter(|_| !p.lobe).map(|r| r.0),
        file: Some(file.into()),
        value: Some(p.height),
        setting: p.lobe.then_some(("ali", "drop_artefacts")),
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

/// `found`: the reference and how many times its area the treated files have; `None` when no reference is named.
pub(super) fn control(id: u32, ratio: f64, found: Option<(&str, f64)>) -> Verdict {
    let what = match found {
        Some((name, x)) => format!("its largest area in the treated files is {x:.1} times {name}, and the products need {ratio} times"),
        None => format!("the treated files do not have {ratio} times the area of the controls, as the products need"),
    };
    hidden(id, what, found.map(|f| f.1), Some(ratio), None)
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

/// Whether the plan has a hypothesis at this m/z, within 5 ppm or the Da of the query (`None`: the run has no hypotheses).
pub(super) fn planned(docs: &Docs, mz: f64, q: &Query) -> Option<bool> {
    let tol = q.da.unwrap_or(mz * 5e-6);
    let near = |m: f64| (m - mz).abs() <= tol;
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

pub(super) fn background(id: u32, measured: Option<Background>) -> Verdict {
    Verdict {
        case: "not_candidate",
        message: format!(
            "Row {id} remains in All signals. No treated trace rose above its local background.{}",
            measured.map_or(String::new(), |b| format!(
                " Highest point {:.0} counts from the baseline, flank variation {:.0}, {:+.2} min from the aligned time.",
                b.height, b.flank_variation, b.apex_offset
            ))
        ),
        row: Some(id),
        ..Verdict::default()
    }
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
pub(super) fn plan_note(v: &mut Verdict, docs: &Docs, q: &Query) {
    let early = ["no_signal", "below_floor", "not_a_peak", "not_aligned"];
    if early.contains(&v.case) && planned(docs, q.mz, q) == Some(false) {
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

/// The files where the detection found the row, against the `n` the rule needs. A row of the blanks alone is in the table with no file that counts.
fn detected_text(t: &Aligned, samples: &[Sample], r: usize, n: usize) -> (String, f64) {
    let found = |count: bool| {
        (0..t.n_files)
            .filter(|&k| decides(&samples[k]) == count)
            .filter(|&k| t.state[r * t.n_files + k] == CELL_DETECTED)
            .count()
    };
    let (seen, aside) = (found(true), found(false));
    let aside = match aside {
        0 => String::new(),
        a => format!(" (and in {a} blank or dark, not counted)"),
    };
    let files = files_of(seen);
    (
        format!("the detection found it in {files}{aside} and the rule needs {n}"),
        seen as f64,
    )
}

/// The highest value of a row over the files that count in a rule.
fn highest(samples: &[Sample], of: impl Fn(usize) -> Option<f64>) -> f64 {
    (0..samples.len())
        .filter(|&k| decides(&samples[k]))
        .filter_map(of)
        .fold(0.0, f64::max)
}

/// The sentence of the rule that rejects a row, with its value and its limit.
pub(super) fn rule(t: &Aligned, samples: &[Sample], r: usize, id: u32, rule: &Rule) -> Verdict {
    let st = |p| Some(("flt", p));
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
            let (w, v) = detected_text(t, samples, r, *n);
            (w, Some(v), Some(*n as f64), st("min_detected"))
        }
        Rule::MinArea(x) => {
            let top = highest(samples, |k| measured(t, r, k));
            let (a, b) = (counts(top), counts(*x));
            let w = format!("its largest area is {a}, under the minimum {b}");
            (w, Some(top), Some(*x), st("min_area"))
        }
        Rule::MinHeight(x) => {
            let height = |k: usize| f64::from(t.height[r * t.n_files + k]);
            let top = highest(samples, |k| measured(t, r, k).map(|_| height(k)));
            let (a, b) = (counts(top), counts(*x));
            let w = format!("its height is {a}, under the minimum {b}");
            (w, Some(top), Some(*x), st("min_height"))
        }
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
        .num(q.ppm)
        .raw(",\"da\":")
        .opt(q.da);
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
    match planned(docs, q.mz, q) {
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
