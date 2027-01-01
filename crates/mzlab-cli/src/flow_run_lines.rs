//! The progress lines of `flow run` on stderr: one per job, what a job dropped, the retimed files and the advice after a memory failure.

use mzlab_core::flow::Job;

use crate::flow_json::JSONL_MARK;

/// The progress line of one job: `[3/9] features.table (feat) ... done in 12.4 s` (`item 2` for a per-file step), `... reused` when it came from
/// the cache, or the error; a second line when the job says what it dropped (`lobes_line`).
pub(crate) fn progress_line(
    (order, file): (&[String], Option<&std::path::Path>),
    job: &Job,
    ms: f64,
    cached: bool,
    made: std::result::Result<&crate::flow::Made, &mzlab_core::Error>,
) -> String {
    let err = made.err();
    let note = made.ok().map_or(String::new(), |m| {
        lobes_line(m.file.as_ref()) + &rt_warp_line(m.file.as_ref())
    });
    if order.last().is_some_and(|x| x == JSONL_MARK) {
        return crate::flow_json::progress_jsonl((order, file), job, ms, cached, err);
    }
    let n = order
        .iter()
        .position(|id| *id == job.instance.id)
        .map_or(0, |k| k + 1);
    let item = job
        .item
        .map(|k| format!(" item {}", k + 1))
        .unwrap_or_default();
    let what = format!(
        "[{n}/{}] {} ({}){item}",
        order.len(),
        job.step.id,
        job.instance.id
    );
    match err {
        None if cached => format!("{what} ... reused{note}"),
        None => format!("{what} ... done in {:.1} s{note}", ms / 1e3),
        Some(e) => {
            let get = |k: &str| {
                e.params
                    .iter()
                    .find(|(n, _)| *n == k)
                    .map(|(_, v)| v.clone())
            };
            format!(
                "{what} ... failed: {}{}",
                crate::error_text::human_error(e),
                memory_advice(e.key, &get, &job.instance.id)
            )
        }
    }
}

/// The line of an alignment that dropped side lobes (`side_lobes_dropped` of its `file`, `run_meta::lobes_note`): the rows per file, in series order.
pub(crate) fn lobes_line(file: Option<&mzlab_core::json::Value>) -> String {
    let Some(n) = file.and_then(|f| f.get("side_lobes_dropped")) else {
        return String::new();
    };
    let n: Vec<String> = n.arr().iter().map(mzlab_core::flow::value_text).collect();
    format!(
        "\n  side lobes dropped per file: {} (Fourier-transform files; drop_artefacts=false keeps them)",
        n.join(", ")
    )
}

/// The line of an alignment with RT correction (`rt_warp` of its `file`, `run_meta::rt_warp_note`): the anchors found, in all and per file, and when the
/// correction is off for lack of them (`warn.feat.rtwarp.noAnchors`) what to do about it, or that they are all at one RT (`warn.feat.rtwarp.oneRt`).
pub(crate) fn rt_warp_line(file: Option<&mzlab_core::json::Value>) -> String {
    rt_far_line(file) + &rt_correction_line(file)
}

/// The files that stay too far apart in RT (`rt_far`, `run_meta::far_note`).
fn rt_far_line(file: Option<&mzlab_core::json::Value>) -> String {
    let Some(f) = file.and_then(|f| f.get("rt_far")) else {
        return String::new();
    };
    let n = |k: &str| {
        f.get(k)
            .and_then(mzlab_core::json::Value::f64)
            .unwrap_or(0.0)
    };
    format!(
        "\n  file {}: {} of the {} strong ions it shares with file {} come out more than {:.2} min apart: another gradient or column? One compound can be in two rows (warn.feat.rtfar)",
        n("file"),
        n("far"),
        n("shared"),
        n("reference"),
        n("limit_min")
    )
}

fn rt_correction_line(file: Option<&mzlab_core::json::Value>) -> String {
    if let Some(span) = file
        .and_then(|f| f.get("rt_drift"))
        .and_then(|d| d.get("span_min"))
        .and_then(mzlab_core::json::Value::f64)
    {
        return format!("\n  RT drift across files: {span:.3} min. Correction is off. Review rt_warp before comparing rows.");
    }
    let Some(w) = file.and_then(|f| f.get("rt_warp")) else {
        return String::new();
    };
    let n = |k: &str| {
        w.get(k)
            .and_then(mzlab_core::json::Value::f64)
            .unwrap_or(0.0)
    };
    let per: Vec<String> = w
        .get("per_file")
        .map_or(&[][..], mzlab_core::json::Value::arr)
        .iter()
        .map(mzlab_core::flow::value_text)
        .collect();
    let method = w
        .get("method")
        .and_then(mzlab_core::json::Value::str)
        .unwrap_or("");
    if w.get("state").and_then(mzlab_core::json::Value::str) == Some("applied") {
        return format!(
            "\n  RT correction ({method}): {} anchors; per file: {}",
            n("anchors"),
            per.join(", ")
        );
    }
    if n("anchors") >= 3.0 {
        return format!(
            "\n  RT correction ({method}) is off: {} anchors found, all at one RT; per file: {} (warn.feat.rtwarp.oneRt)",
            n("anchors"),
            per.join(", ")
        );
    }
    format!(
        "\n  RT correction ({method}) is off: {} anchors found (3 needed) over {} of {} files; per file: {} (warn.feat.rtwarp.noAnchors; \
         widen rt_coarse_gap or check that the files share peaks)",
        n("anchors"),
        n("active_files"),
        n("files"),
        per.join(", ")
    )
}

/// For a memory refusal, a second line that says it in words and names the next step: the budget of the index builder (`--set`), the working memory
/// (`--budget-mb`) or fewer files at once. Empty for any other error.
pub(crate) fn memory_advice(
    key: &str,
    get: &dyn Fn(&str) -> Option<String>,
    instance: &str,
) -> String {
    if key != "error.memoryBudget" {
        return String::new();
    }
    let p = |k: &str| get(k).and_then(|v| v.parse::<usize>().ok());
    let phase = get("fase");
    match (phase.as_deref(), p("stima_mb"), p("budget_mb")) {
        (Some("indexPeaks"), Some(est), Some(cap)) => format!(
            "\n    the densest 1-Da m/z range of this file holds at least {est} MB of peaks and the index builder holds {} of one range \
             (twice its budget): try --set {instance}.budget={} (bytes; the index is the same at any budget)",
            if cap > 0 { format!("at most {cap} MB") } else { "less than 1 MB".to_string() },
            // the count may have stopped early (a lower bound): twice what it says, and never below the default
            est.next_power_of_two().max(2 * cap).max(64) << 20
        ),
        (Some("detect"), Some(est), Some(cap)) => format!(
            "\n    detecting this file needs about {est} MB and the budget is {cap} MB: give more working memory with --budget-mb {est}, or detect less of \
             it with --set {instance}.rt_range=A,B or a higher --set {instance}.floor="
        ),
        (Some("read"), Some(est), Some(cap)) => format!(
            "\n    reading the mzML files of this step whole needs about {est} MB and the budget is {cap} MB: give more working memory with --budget-mb {est}, \
             or give the step fewer files"
        ),
        (Some(f), Some(est), Some(cap)) => format!(
            "\n    the {f} phase needs about {est} MB and the budget is {cap} MB: give more working memory with --budget-mb N, or run fewer files at once"
        ),
        _ => "\n    memory could not be reserved: close other programs or run fewer files at once (--workers 1)".to_string(),
    }
}
