//! `mzlab-cli table compare`: every feature of a time-course table against its reference (t0) and its blank columns, to flag candidate transformation products.
//! The JSON is `compare/1`, with no final newline, the same bytes the Flow step `table.compare@1` writes (`mzlab_feat::flow_compare`); `--format csv` is one row per feature of the same
//! document; `--dry-run` prints `compare-plan/1` (the columns of every role with their times, the parameters and the choices) and computes nothing.

use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, Value};
use mzlab_core::jsonb::{num, text, write};

use crate::extract;
use crate::Outcome;

pub const HELP: &str = "mzlab-cli table compare: each feature against the reference (t0) and the blank, to flag candidate transformation products.

usage: mzlab-cli table compare TABLE [--ref SEL] [--blank SEL] [--samples FILE.json] [--quantity area|height] [--factor F] [--pseudocount auto|noise|median|N]
                               [--response-band B]
                               [--index LIST] [--format json|csv] [--json] [--dry-run] [--out PATH]

  TABLE         the `features` CSV (mzmine full table, areas) or a .mzfeat
  --ref SEL     the reference columns (default: the time-0 columns, role t0 or time 0); --blank SEL the blank columns (optional: none means no blank rule). SEL: comma list of case-insensitive globs over the column names (t0*, MQ*,blank*),
                or role:blank, role:reference (kind:, type: alike), time:0 (these need --samples). Every other column is treated, except the blanks, dark controls, infusions, standards and QCs of --samples. A column in both lists is exit 2
  --samples F   a samples/1 document (`sample table`): the roles and times; without it the times are parsed from the column names
  --quantity Q  area (default) or height (.mzfeat only)
  --factor F    ratio a feature needs against the reference and the blank (default 3)
  --pseudocount auto (default: 3 x the median of the positive blank values; with no blank, the noise of each row with --index, else the smallest detected value of a .mzfeat), noise, median (3 x the median of the positive time-0 values, else 1000) or a number
  --response-band B  a file whose response (median of its persistent ions over their series median) is under B or over 1/B is named in `warnings` (default 0.5); evidence only, nothing is normalized
  --index LIST  comma list of the .mzidx of the time-0 files: without a blank, a row is absent at time 0 unless it is above the noise of its own RT window there
  --format F    json (default, compare/1) or csv (one row per feature, reasons joined by ;)
  --json        the same as --format json (it cannot be given with --format csv)
  --dry-run     print compare-plan/1 and compute nothing
  --out PATH    write there instead of the standard output

Class (sorts and filters only, every row is kept): no_signal, blank_artefact, candidate, decreasing, unchanged; the first rule that matches decides (see `choices`).
Exit codes: 0 ok; 2 usage (bad option, --json with --format csv, a column in both lists, a role: selector without --samples); 4 table or samples missing or unreadable, or two columns with one name; 5 selector matches no column; 6 --out cannot be written.";

struct Job {
    table: std::path::PathBuf,
    samples: Option<std::path::PathBuf>,
    index: Vec<std::path::PathBuf>,
    params: Vec<(String, Value)>,
    csv: bool,
    dry: bool,
    out: Option<std::path::PathBuf>,
}

fn job(args: Vec<String>) -> std::result::Result<std::result::Result<Job, &'static str>, String> {
    let valued = [
        "--ref",
        "--blank",
        "--samples",
        "--quantity",
        "--factor",
        "--response-band",
        "--pseudocount",
        "--index",
        "--format",
        "--out",
    ];
    // `parse` drops `--json` (it is the default here); it only matters next to `--format csv`
    let json = args.iter().any(|a| a == "--json");
    let Some(p) = extract::parse(args, &valued, &["--dry-run"])? else {
        return Ok(Err(HELP));
    };
    let table = match p.pos.as_slice() {
        [t] => std::path::PathBuf::from(t),
        [] => return Err("table compare needs a table".into()),
        _ => return Err("table compare takes one table".into()),
    };
    let mut params: Vec<(String, Value)> = Vec::new();
    for k in ["ref", "blank"] {
        if let Some(v) = p.get(&format!("--{k}")) {
            params.push((k.into(), text(v)));
        }
    }
    if let Some(q) = p.get("--quantity") {
        params.push(("quantity".into(), text(q)));
    }
    if let Some(v) = p.num("--factor")? {
        params.push(("factor".into(), num(v)));
    }
    if let Some(v) = p.num("--response-band")? {
        params.push(("response_band".into(), num(v)));
    }
    match p.get("--pseudocount") {
        None | Some("auto") => {}
        Some(r @ ("noise" | "median")) => params.push(("pseudocount_rule".into(), text(r))),
        Some(_) => params.push((
            "pseudocount".into(),
            num(p.num("--pseudocount")?.unwrap_or(f64::NAN)),
        )),
    }
    let csv = p.csv()?;
    if json && csv {
        return Err("--json and --format csv exclude each other".into());
    }
    Ok(Ok(Job {
        table,
        samples: p.get("--samples").map(Into::into),
        index: p.get("--index").map_or_else(Vec::new, |l| {
            l.split(',')
                .filter(|x| !x.is_empty())
                .map(Into::into)
                .collect()
        }),
        params,
        csv,
        dry: p.flag("--dry-run"),
        out: p.out(),
    }))
}

fn read(path: &std::path::Path) -> Result<Vec<u8>> {
    std::fs::read(path).map_err(|e| unread(path, &e))
}

fn unread(path: &std::path::Path, e: &std::io::Error) -> Error {
    Error::new("err.flow.io").with("detail", format!("{}: {e}", path.display()))
}

const COLUMNS: [&str; 17] = [
    "id",
    "mz",
    "rt_min",
    "ref_level",
    "blank_level",
    "max_treated",
    "max_file",
    "t_max_min",
    "ratio_ref",
    "ratio_blank",
    "log2fc_ref",
    "log2fc_blank",
    "absent_in_reference",
    "shape",
    "rho",
    "blank_rho",
    "class",
];

fn cell(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::Str(s)) => {
            let s = &*mzlab_core::csv_safe::safe_cell(s);
            if s.contains([',', '"', '\n', '\r']) {
                format!("\"{}\"", s.replace('"', "\"\""))
            } else {
                s.to_string()
            }
        }
        Some(other) => write(other),
    }
}

/// The CSV of a `compare/1` text: one row per feature, in the order of the table; `reasons` joined by `;`.
fn to_csv(doc: &str) -> Result<String> {
    let v = parse(doc.as_bytes())?;
    let mut out = COLUMNS.join(",") + ",reasons\n";
    for r in v.get("rows").map(Value::arr).unwrap_or(&[]) {
        let reasons: Vec<&str> = r
            .get("reasons")
            .map(Value::arr)
            .unwrap_or(&[])
            .iter()
            .filter_map(Value::str)
            .collect();
        let cells: Vec<String> = COLUMNS.iter().map(|k| cell(r.get(k))).collect();
        out += &format!("{},{}\n", cells.join(","), reasons.join(";"));
    }
    Ok(out)
}

/// The answer text: the plan with `--dry-run`, else `compare/1` (or its CSV), with the row noise read from the indexes.
fn answer(j: &Job) -> Result<String> {
    let bytes = read(&j.table)?;
    let samples = j.samples.as_deref().map(read).transpose()?;
    // an index is read only where the noise of a row is needed: a missing one is said also where it is not
    for path in &j.index {
        std::fs::File::open(path).map_err(|e| unread(path, &e))?;
    }
    let name = j
        .table
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let mut params = j.params.clone();
    let names: Vec<String> = j
        .index
        .iter()
        .map(|x| x.to_string_lossy().into_owned())
        .collect();
    let mut open = |k: usize| -> Result<(Box<dyn mzlab_core::idxread::ReadAt>, u64)> {
        let f = std::fs::File::open(&j.index[k]).map_err(|e| unread(&j.index[k], &e))?;
        let size = f
            .metadata()
            .map_err(|e| Error::new("error.io").with("detail", e.to_string()))?
            .len();
        Ok((Box::new(f), size))
    };
    if !j.dry
        && let Some(t) = mzlab_feat::presence_noise::row_noise_text(
            mzlab_feat::presence_noise::Kind::Compare,
            &params,
            &name,
            &bytes,
            samples.as_deref(),
            &names,
            &mut open,
        )?
    {
        params.push(("row_noise".into(), text(&t)));
    }
    let params = params;
    if j.dry {
        return mzlab_feat::flow_compare::plan_text(&j.params, &name, &bytes, samples.as_deref());
    }
    let doc = mzlab_feat::flow_compare::compare_text(&params, &name, &bytes, samples.as_deref())?;
    if j.csv {
        to_csv(&doc)
    } else {
        Ok(doc)
    }
}

pub fn run(args: Vec<String>) -> Outcome {
    let j = match job(args) {
        Ok(Ok(j)) => j,
        Ok(Err(h)) => return Outcome::ok(format!("{h}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    match answer(&j) {
        Err(e) if e.key == "err.compare.duplicate" => Outcome::fail_error(&e).with_hint(
            &crate::samples_import::say("err.compare.duplicateHint", &[]),
        ),
        Err(e) if e.key == "err.compare.selector" => {
            let roles = mzlab_core::samples::TYPES.join(", ");
            Outcome::fail_error(&e).with_hint(&crate::samples_import::say(
                "err.compare.selectorHint",
                &[("roles", roles)],
            ))
        }
        Err(e) => crate::sample_select::fail(&e),
        Ok(t) => crate::emit(t, &j.out),
    }
}

#[path = "table_pair_cmd.rs"]
pub(crate) mod pair;

#[cfg(test)]
#[path = "table_compare_noise_tests.rs"]
mod noise_tests;
