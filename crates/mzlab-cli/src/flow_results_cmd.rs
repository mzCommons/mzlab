//! `mzlab-cli flow results RUNDIR`: the table of the results of a finished run, one line per compound with every file, as CSV or as a workbook, all the
//! rows or the ones the filters keep. The table is `mzlab_feat::flow_results`, the same as the download of the page, so both write the same bytes.

use std::path::{Path, PathBuf};

use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, Value};
use mzlab_feat::flow_results::{rows, Filter, Inputs, Request, Results};

use super::Entry;
use crate::Outcome;

const HELP: &str = "mzlab-cli flow results: the table of the results of a run, one line per compound and area and height of every file.

usage: mzlab-cli flow results RUNDIR [--out FILE.csv|FILE.xlsx] [--format csv|xlsx] [filters] [--left-out] [--json]

  RUNDIR          the --out folder of `flow run`, a group folder of `flow batch`, or a folder made by `flow open`
  --out FILE      where to write it (.xlsx: a workbook); without it the CSV goes to stdout. An existing file is replaced
  --mz MIN:MAX    keep the rows with m/z in this range (one side may be empty)
  --rt MIN:MAX    keep the rows with RT (min) in this range
  --min-area A    keep the rows whose largest area is at least A
  --ms2, --no-ms2 keep the rows with, or without, an MS2 spectrum
  --tp-only       keep the molecule and its products
  --course WORD   keep one course: rises, falls, \"rises then falls\", steady
  --text WORDS    keep the rows with this text in the name, formula, role or notes, or whose m/z starts with it
  --left-out      also the rows the blank and QC filters of the run left out
  --json          flow-results/1 on stdout instead of the table: {total, ids}
columns: id, mz, q3, rt, rt_range:min, rt_range:max, charge, name, role, formula, formula_status, delta_mz_parent, reaction, score, level, ms2, detected, files,
max_area, course, half_life_min, conditions, location_tier, location_atoms, reaction_rules, reaction_atoms, detail_level, detail_reason, where_stays, where_changes, where_lost, where_reason, evidence, checks, contaminant, halogen, series, suspects, lists, then datafile:F:area, :height, :feature_state
exit: 0 done; 2 usage; 3 a file of the run is not valid; 4 RUNDIR or a needed file is missing; 6 FILE cannot be written

example: mzlab-cli flow results run --tp-only --min-area 1000 --out products.xlsx";

pub(super) const ENTRY: Entry = Entry::new(
    "flow results",
    "mzlab-cli flow results RUNDIR [--out FILE] [--tp-only]   results table",
    run,
)
.schema("flow-results/1")
.exits(&[0, 2, 3, 4, 6]);

struct Args {
    dir: PathBuf,
    out: Option<PathBuf>,
    format: Option<String>,
    filter: Filter,
    left_out: bool,
    json: bool,
}

/// `MIN:MAX`, one side may be empty.
fn range(text: &str) -> Option<(Option<f64>, Option<f64>)> {
    let (a, b) = text.split_once(':')?;
    let side = |s: &str| match s.trim() {
        "" => Some(None),
        s => s.parse::<f64>().ok().filter(|v| v.is_finite()).map(Some),
    };
    Some((side(a)?, side(b)?))
}

fn arguments(args: Vec<String>) -> std::result::Result<Args, String> {
    let (mut dir, mut out, mut format) = (None, None, None);
    let (mut filter, mut left_out, mut json) = (Filter::default(), false, false);
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        let mut value = || it.next().ok_or_else(|| format!("{a} needs a value"));
        match a.as_str() {
            "--out" => out = Some(PathBuf::from(value()?)),
            "--format" => {
                let f = value()?;
                if f != "csv" && f != "xlsx" {
                    return Err("--format is csv or xlsx".into());
                }
                format = Some(f);
            }
            "--mz" => {
                (filter.mz_min, filter.mz_max) = range(&value()?).ok_or("--mz needs MIN:MAX")?
            }
            "--rt" => {
                (filter.rt_min, filter.rt_max) = range(&value()?).ok_or("--rt needs MIN:MAX")?
            }
            "--min-area" => {
                filter.area_min = Some(value()?.parse().map_err(|_| "--min-area needs a number")?);
            }
            "--ms2" => filter.ms2 = Some(true),
            "--no-ms2" => filter.ms2 = Some(false),
            "--tp-only" => filter.tp = true,
            "--course" => filter.course = value()?,
            "--text" => filter.text = value()?,
            "--left-out" => left_out = true,
            "--json" => json = true,
            s if s.starts_with("--") => return Err(format!("unknown option {s}")),
            _ if dir.is_none() => dir = Some(PathBuf::from(a)),
            _ => return Err("one run folder only".into()),
        }
    }
    Ok(Args {
        dir: dir.ok_or("usage: mzlab-cli flow results RUNDIR [--out FILE] [filters]")?,
        out,
        format,
        filter,
        left_out,
        json,
    })
}

fn read(path: &Path) -> Result<Vec<u8>> {
    std::fs::read(path).map_err(|e| crate::error_text::file_error(path.display(), &e))
}

fn doc(path: &Path) -> Result<Value> {
    parse(&read(path)?).map_err(|_| Error::new("err.cli.file").with("path", path.display()))
}

/// The text of `name` in the run folder or beside it, empty when there is none.
fn beside(run: &Path, name: &str) -> String {
    [Some(run), run.parent()]
        .into_iter()
        .flatten()
        .find_map(|d| std::fs::read_to_string(d.join(name)).ok())
        .unwrap_or_default()
}

/// The table of the run: the one with the products (`tp.link`), else the final one.
fn table_of(run: &Path, plan: &Value, prov: &Value) -> Result<PathBuf> {
    let linked = plan
        .get("steps")
        .map_or(&[][..], Value::arr)
        .iter()
        .filter(|s| {
            s.get("step")
                .and_then(Value::str)
                .is_some_and(|x| x.starts_with("tp.link@"))
        })
        .filter_map(|s| s.get("id").and_then(Value::str))
        .map(|id| run.join(format!("{id}.mzfeat")))
        .find(|p| p.is_file());
    linked
        .or_else(|| {
            mzlab_ops::flowpkg::folder::tables(plan, prov)
                .1
                .map(|n| run.join(n))
        })
        .ok_or_else(|| Error::new("err.cli.file").with("path", run.join("*.mzfeat").display()))
}

/// The rows of the run in `dir` (a run folder, or the group folder that holds one) that `request` keeps.
pub(super) fn of_run(dir: &Path, request: &Request) -> Result<Results> {
    let inside = dir.join("run");
    let run = if !dir.join("plan.json").is_file() && inside.join("plan.json").is_file() {
        inside
    } else {
        dir.to_path_buf()
    };
    let (plan, prov) = (doc(&run.join("plan.json"))?, doc(&run.join("prov.json"))?);
    let table = read(&table_of(&run, &plan, &prov)?)?;
    let samples = beside(&run, "samples.json");
    // a run made without samples.json has none: the files are those of the table
    let samples = match samples.is_empty() {
        true => Vec::new(),
        false => mzlab_feat::samples::from_json(samples.as_bytes())?,
    };
    let parent = beside(&run, "parent.json");
    let mut names: Vec<String> = std::fs::read_dir(&run)
        .map_err(|e| crate::error_text::file_error(run.display(), &e))?
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.ends_with(".json"))
        .collect();
    names.sort();
    let texts: Vec<String> = names
        .iter()
        .map(|n| std::fs::read_to_string(run.join(n)).unwrap_or_default())
        .collect();
    let files: Vec<(&str, &str)> = names
        .iter()
        .zip(&texts)
        .map(|(n, t)| (n.as_str(), t.as_str()))
        .collect();
    let input = Inputs {
        table: &table,
        samples: &samples,
        parent: &parent,
        files: &files,
    };
    rows(&input, request)
}

fn made(a: &Args) -> Result<Outcome> {
    let request = Request {
        filter: a.filter.clone(),
        ids: None,
        left_out: a.left_out,
    };
    let results = of_run(&a.dir, &request)?;
    let xlsx = a.format.as_deref() == Some("xlsx")
        || a.format.is_none()
            && a.out
                .as_ref()
                .and_then(|p| p.extension())
                .is_some_and(|x| x.eq_ignore_ascii_case("xlsx"));
    if xlsx && a.out.is_none() {
        return Ok(Outcome::fail("a workbook needs --out FILE.xlsx"));
    }
    if let Some(out) = &a.out {
        let bytes = if xlsx {
            results.to_xlsx()
        } else {
            results.to_csv().into_bytes()
        };
        crate::emit::write_whole(out, &bytes).map_err(|e| crate::emit::output_error(out, e))?;
    }
    Ok(match (a.json, &a.out) {
        (true, _) => Outcome::ok((results.to_json() + "\n").into_bytes()),
        (false, None) => Outcome::ok(results.to_csv().into_bytes()),
        (false, Some(_)) => Outcome::ok(Vec::new()),
    })
}

fn run(args: Vec<String>) -> Outcome {
    if args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome::ok(format!("{HELP}\n").into_bytes());
    }
    match arguments(args) {
        Ok(a) => made(&a).unwrap_or_else(|e| Outcome::fail_error(&e)),
        Err(e) => Outcome::fail(&e),
    }
}
