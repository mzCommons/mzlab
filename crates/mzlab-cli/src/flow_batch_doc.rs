//! The answer of `flow batch`: `flowbatch/1` (stable keys, no times) and the text form, plus the records of a group that was only planned or not reached.

use std::path::{Path, PathBuf};

use mzlab_core::flow::auto::{Auto, Facts, Group};
use mzlab_core::json::Out;

use super::{Args, FileRec, GroupRec};
use crate::exit;
use crate::Outcome;

fn files_of(g: &Group, state: &'static str) -> Vec<FileRec> {
    g.files
        .iter()
        .map(|f| FileRec {
            file: f.clone(),
            role: g
                .roles
                .iter()
                .find(|r| r.file == *f)
                .map_or(String::new(), |r| r.role.clone()),
            state,
            step: String::new(),
            error_key: String::new(),
        })
        .collect()
}

fn bytes_of(g: &Group, facts: &[(PathBuf, Facts)]) -> u64 {
    facts
        .iter()
        .filter(|(_, f)| g.files.contains(&f.name))
        .map(|(_, f)| f.bytes.unwrap_or(0))
        .sum()
}

fn rec(
    g: &Group,
    facts: &[(PathBuf, Facts)],
    state: &'static str,
    files: &'static str,
) -> GroupRec {
    let bad = g.problems.first();
    GroupRec {
        group: g.clone(),
        state: if bad.is_some() { "invalid" } else { state },
        files: files_of(g, files),
        problem: bad.map(|(i, k)| (i.clone(), k.clone())),
        run: None,
        then: Vec::new(),
        input_bytes: bytes_of(g, facts),
    }
}

/// A group of `--dry-run`: planned and checked, nothing run.
pub(super) fn planned(g: &Group, facts: &[(PathBuf, Facts)]) -> GroupRec {
    rec(g, facts, "planned", "planned")
}

/// A group the time limit left before it started.
pub(super) fn unreached(g: &Group, facts: &[(PathBuf, Facts)]) -> GroupRec {
    rec(g, facts, "stopped", "not processed")
}

/// The file `<instance>.<ext>` of the run folder of the last instance of one of `steps`, as a path under `out`, if it exists.
fn made(out: &Path, r: &GroupRec, steps: &[&str], ext: &str) -> Option<String> {
    let inst = r
        .group
        .plan
        .steps
        .iter()
        .rev()
        .find(|s| steps.contains(&s.step.as_str()))?;
    let rel = format!("{}/run/{}.{ext}", r.group.id, inst.id);
    out.join(&rel).exists().then_some(rel)
}

fn group_json(o: &mut Out, out: &Path, a: &Args, r: &GroupRec) {
    let g = &r.group;
    o.raw("{\"group\":")
        .str(&g.id)
        .raw(",\"preset\":")
        .str(&g.preset);
    o.raw(",\"reason\":")
        .str(&g.reason)
        .raw(",\"state\":")
        .str(r.state);
    files_json(o, r);
    o.raw("],\"run\":");
    o.str(&format!("{}/run", g.id));
    table_json(o, out, r);
    cells_json(o, r);
    preflight_json(o, a, r);
    if let Some((inst, key)) = &r.problem {
        o.raw(",\"problem\":{\"instance\":")
            .str(inst)
            .raw(",\"error_key\":")
            .str(key)
            .raw("}");
    }
    retry_json(o, r);
    o.raw("}");
}

fn files_json(o: &mut Out, r: &GroupRec) {
    o.raw(",\"files\":[");
    for (k, f) in r.files.iter().enumerate() {
        o.raw(if k > 0 { "," } else { "" })
            .raw("{\"file\":")
            .str(&f.file);
        o.raw(",\"role\":")
            .str(&f.role)
            .raw(",\"state\":")
            .str(f.state);
        if f.state == "error" {
            o.raw(",\"step\":")
                .str(&f.step)
                .raw(",\"error_key\":")
                .str(&f.error_key);
        }
        o.raw("}");
    }
}

/// Whether the last run of the group had an instance of `step`.
fn ran(r: &GroupRec, step: &str) -> bool {
    let run = r.run.as_ref();
    run.is_some_and(|run| run.activities.iter().any(|a| a.step.starts_with(step)))
}

fn table_json(o: &mut Out, out: &Path, r: &GroupRec) {
    let done = r.files.iter().filter(|f| f.state == "done").count();
    o.raw(",\"table\":");
    let mrm = ran(r, "features.mrm");
    let steps = ["features.gapfill", "features.align", "features.mrm"];
    match made(out, r, &steps, "mzfeat") {
        Some(t) if matches!(r.state, "complete" | "partial") => {
            o.raw("{\"file\":")
                .str(&t)
                .raw(",\"files\":")
                .num(done as f64);
            let csv = made(out, r, &["export.table_csv"], "csv");
            o.raw(",\"csv\":");
            match csv {
                Some(c) => o.str(&c),
                None => o.raw("null"),
            };
            o.raw(",\"one_file\":")
                .raw(if done == 1 { "true" } else { "false" });
            o.raw(",\"rt_correction\":").raw(match (done, mrm) {
                (0 | 1, _) => "\"none: one file\"",
                (_, true) => "\"none: MRM\"",
                _ => "\"as the plan\"",
            });
            o.raw("}");
        }
        _ => {
            o.raw("null");
        }
    }
}

fn preflight_json(o: &mut Out, a: &Args, r: &GroupRec) {
    let g = &r.group;
    o.raw(",\"preflight\":{\"files\":")
        .num(g.files.len() as f64);
    o.raw(",\"input_mb\":")
        .num((r.input_bytes as f64 / 1_048_576.0 * 10.0).round() / 10.0);
    let budget = a.budget_mb.unwrap_or_else(|| {
        mzlab_core::budget_auto::share_mb(mzlab_core::budget_auto::native_auto_mb(), a.workers)
    });
    o.raw(",\"budget_mb\":")
        .num(budget.round())
        .raw(",\"workers\":")
        .num(a.workers as f64);
    o.raw(",\"align\":");
    match r
        .run
        .as_ref()
        .and_then(|run| run.activities.iter().find_map(|x| x.mem.clone()))
    {
        Some(m) => o
            .raw("{\"mb\":")
            .num((m.mb * 10.0).round() / 10.0)
            .raw(",\"via\":")
            .str(m.via)
            .raw("}"),
        None => o.raw("null"),
    };
    o.raw("}");
}

fn retry_json(o: &mut Out, r: &GroupRec) {
    let lost: Vec<&FileRec> = r.files.iter().filter(|f| f.state == "error").collect();
    if !lost.is_empty() {
        o.raw(",\"retry\":{\"files\":[");
        for (k, f) in lost.iter().enumerate() {
            o.raw(if k > 0 { "," } else { "" })
                .raw("{\"file\":")
                .str(&f.file);
            o.raw(",\"from\":").str(&f.step).raw("}");
        }
        o.raw("],\"then\":[");
        for (k, s) in r.then.iter().enumerate() {
            o.raw(if k > 0 { "," } else { "" }).str(s);
        }
        o.raw("],\"command\":\"run the same flow batch command again\"}");
    }
}

/// What each cell of the table is: the unit, the algorithm that measured it and where the limits are kept (read from the plan the group ran).
fn cells_json(o: &mut Out, r: &GroupRec) {
    o.raw(",\"cells\":");
    let Some(run) = r
        .run
        .as_ref()
        .filter(|_| matches!(r.state, "complete" | "partial"))
    else {
        o.raw("null");
        return;
    };
    let det = run
        .activities
        .iter()
        .find(|a| a.step.starts_with("features.detect") || a.step.starts_with("features.mrm"));
    let Some(det) = det else {
        o.raw("null");
        return;
    };
    let mrm = det.step.starts_with("features.mrm");
    let from = det
        .params
        .iter()
        .find(|(k, _)| k == "area_from")
        .and_then(|(_, v)| v.str())
        .unwrap_or(if mrm { "chromatogram" } else { "" });
    let bounds = if mrm {
        "apex and width of each peak, in minutes (the .mzfeat)"
    } else {
        "left and right of each peak, in minutes (the .mzfeatf of each file)"
    };
    o.raw("{\"unit\":\"counts x s\",\"algorithm\":")
        .str(det.algorithm.as_deref().unwrap_or(&det.step));
    o.raw(",\"area_from\":").str(from);
    o.raw(",\"bounds\":").str(bounds);
    o.raw(",\"states\":[\"detected\",\"filled\",\"absent\",\"not acquired\",\"error\",\"not processed\"]}");
}

/// The document, the text form and the exit code; `batch.json` is written unless the run was a dry one.
pub(super) fn answer(out: &Path, a: &Args, auto: &Auto, recs: &[GroupRec]) -> Outcome {
    let code = if recs.is_empty() {
        exit::DATA
    } else if recs.iter().any(|r| r.state == "invalid") {
        exit::INTEGRITY
    } else if recs.iter().any(|r| r.state == "stopped") {
        exit::TIMEOUT
    } else if recs.iter().any(|r| matches!(r.state, "failed" | "partial"))
        || auto.skipped.iter().any(|s| s.reason == "unreadable")
    {
        exit::DATA
    } else {
        exit::OK
    };
    let mut o = Out::default();
    o.raw("{\"schema\":\"flowbatch/1\",\"code\":")
        .int(i64::from(code));
    o.raw(",\"preset\":").str(&auto.preset).raw(",\"groups\":[");
    for (k, r) in recs.iter().enumerate() {
        o.raw(if k > 0 { "," } else { "" });
        group_json(&mut o, out, a, r);
    }
    o.raw("],\"left_out\":[");
    for (k, s) in auto.skipped.iter().enumerate() {
        o.raw(if k > 0 { "," } else { "" })
            .raw("{\"file\":")
            .str(&s.file);
        o.raw(",\"reason\":")
            .str(s.reason)
            .raw(",\"detail\":")
            .str(&s.detail)
            .raw("}");
    }
    let all = recs.iter().flat_map(|r| &r.files);
    let count = |s: &str| all.clone().filter(|f| f.state == s).count();
    o.raw("],\"totals\":{\"files\":")
        .num((all.clone().count() + auto.skipped.len()) as f64);
    o.raw(",\"done\":").num(count("done") as f64);
    let unread = auto
        .skipped
        .iter()
        .filter(|s| s.reason == "unreadable")
        .count();
    o.raw(",\"error\":").num((count("error") + unread) as f64);
    o.raw(",\"not_processed\":")
        .num(count("not processed") as f64);
    o.raw("}}\n");
    let mut text = String::new();
    for r in recs {
        let n = r.files.len();
        text += &format!(
            "{}  {}  {}  {} files\n",
            r.group.id, r.group.preset, r.state, n
        );
        for f in r.files.iter().filter(|f| f.state == "error") {
            text += &format!("  {}  failed at {}: {}\n", f.file, f.step, f.error_key);
        }
        if let Some((i, k)) = &r.problem {
            text += &format!("  group failed {i} {k}\n");
        }
    }
    for s in &auto.skipped {
        text += &format!("left out  {}  {} {}\n", s.file, s.reason, s.detail);
    }
    if !a.dry
        && let Err(e) =
            std::fs::create_dir_all(out).and_then(|_| std::fs::write(out.join("batch.json"), &o.0))
    {
        let err = mzlab_core::error::Error::new("err.cli.out")
            .with("path", out.display().to_string())
            .with("message", e.to_string());
        return Outcome::fail_error(&err);
    }
    let mut res = Outcome::ok(if a.json {
        o.0.into_bytes()
    } else {
        text.into_bytes()
    });
    res.code = code;
    res
}
