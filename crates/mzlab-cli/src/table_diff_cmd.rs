//! `mzlab-cli table diff`: what changed between two feature tables of the same files (`tablediff/1` or its CSV). One engine,
//! `mzlab_feat::tablediff::table_diff`: the same bytes as the export `table_diff` of the `table` `.wasm` and the app route `feat/table (kind=diff)`.

use mzlab_core::json::quoted;

use crate::emit::{over_input, usage};
use crate::samples_import::say;
use crate::Outcome;

pub const HELP: &str = "mzlab-cli table diff: what changed between two feature tables of the same files (two parameter sets, two versions), row by row (tablediff/1).

usage: mzlab-cli table diff A.mzfeat B.mzfeat [--samples FILE.json] [--set NAME=VALUE...] [--format json|csv] [--json] [--out PATH]

  A, B              the two .mzfeat; files that differ (SHA-256 of the inputs) are refused (exit 1) unless allow_other_files=1
  --samples FILE    samples/1 with a blank and samples: a kept pair at the blank level in one table only is blank_changed
  --set NAME=VALUE  ppm 5 and da 0.002 (m/z: the larger of the two; da 0.3 on unit-resolution tables), rt_tol 0.1 (min),
                    move_factor 3, blank_fold 3, allow_other_files 0|1, list_kept 0|1 (list the kept groups too)
  --format F        json (tablediff/1, the default) or csv (one line per group, kept ones too)
  --json            the same as --format json
  --out PATH        write there instead of the standard output

Classes: kept, moved, gained, lost, split (1 row of A, many of B), merged, regrouped (many to many), blank_changed; every row of both tables is in exactly
one. Rows are linked when m/z and RT agree; a group is never cut by picking one partner. Nothing is changed in either table; the recipe values that
differ are listed. Stderr: the counts and the tolerances used.
Exit codes: 0 ok; 1 the tables are not of the same files; 2 usage (bad option, --set or format); 4 a table or the samples missing or unreadable; 6 --out cannot be written.";

/// The `--set` values as the JSON object the engine reads: a number stays a number, anything else is a string the engine checks.
fn params(sets: &[&str]) -> Result<String, Outcome> {
    let mut out = Vec::new();
    for s in sets {
        let Some((k, v)) = s.split_once('=') else {
            return Err(usage(&format!("--set takes NAME=VALUE, not {s}")));
        };
        let v = v.trim();
        let val = match v.parse::<f64>() {
            Ok(x) if x.is_finite() => x.to_string(),
            _ => quoted(v),
        };
        out.push(format!("{}:{val}", quoted(k.trim())));
    }
    Ok(if out.is_empty() {
        String::new()
    } else {
        format!("{{{}}}", out.join(","))
    })
}

pub(crate) fn run(args: Vec<String>) -> Outcome {
    // The shared argument parser consumes --json without recording it.
    let json = args.iter().any(|a| a == "--json");
    let p = match crate::extract::parse(args, &["--set", "--out", "--samples", "--format"], &[]) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    if p.pos.len() != 2 {
        return usage("table diff needs two .mzfeat: mzlab-cli table diff --help");
    }
    let csv = match p.get("--format") {
        None | Some("json") => false,
        Some("csv") if !json => true,
        Some("csv") => return usage("--json and --format csv: one of the two"),
        Some(f) => return usage(&format!("--format {f}: json or csv")),
    };
    let params = match params(&p.all("--set")) {
        Ok(v) => v,
        Err(o) => return o,
    };
    let out = p.out();
    let ins: Vec<&str> = p
        .pos
        .iter()
        .map(String::as_str)
        .chain(p.get("--samples"))
        .collect();
    if let Some(o) = over_input(&out, ins) {
        return o;
    }
    let read = |path: &str| {
        std::fs::read(path)
            .map_err(|e| Outcome::fail_error(&crate::error_text::file_error(path, &e)))
    };
    let (mut ba, mut bb) = match (read(&p.pos[0]), read(&p.pos[1])) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(o), _) | (_, Err(o)) => return o,
    };
    let samples = match p.get("--samples").map(read).transpose() {
        Ok(s) => s.unwrap_or_default(),
        Err(o) => return o,
    };
    let (na, nb) = (ba.len() as u64, bb.len() as u64);
    let mut go = |csv: bool| {
        mzlab_feat::tablediff::table_diff((&mut ba, na), (&mut bb, nb), &params, &samples, csv)
    };
    let doc = match go(false) {
        Ok(d) => d,
        Err(e) => return Outcome::fail_error(&e),
    };
    let text = if csv {
        match go(true) {
            Ok(t) => t,
            Err(e) => return Outcome::fail_error(&e),
        }
    } else {
        format!("{doc}\n")
    };
    let mut done = crate::emit(text, &out);
    if done.code == 0 {
        done.stderr = summary(&doc) + "\n";
    }
    done
}

/// The stderr line: rows of each table, groups per class and the tolerances, read from the document.
fn summary(doc: &str) -> String {
    let Ok(v) = mzlab_core::json::parse(doc.as_bytes()) else {
        return String::new();
    };
    let n = |path: &[&str]| {
        path.iter()
            .try_fold(&v, |x, k| x.get(k))
            .and_then(|x| x.f64())
            .map_or(String::new(), |x| x.to_string())
    };
    let mut vals = vec![("a", n(&["a", "rows"])), ("b", n(&["b", "rows"]))];
    for c in [
        "kept",
        "moved",
        "gained",
        "lost",
        "split",
        "merged",
        "regrouped",
        "blank_changed",
    ] {
        vals.push((c, n(&["counts", c])));
    }
    for k in ["ppm", "da", "rt_tol"] {
        vals.push((k, n(&["params", k])));
    }
    say("err.cli.tablediff.summary", &vals)
}

#[cfg(test)]
#[path = "table_diff_cmd_tests.rs"]
mod tests;
