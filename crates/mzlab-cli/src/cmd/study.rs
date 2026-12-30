//! `mzlab-cli study`: the tables of several analyses of one study joined by a sample sheet, and the associations between them (`mzlab_feat::study`, the
//! same bytes as the site and the app).

use std::path::Path;

use mzlab_core::error::Error;
use mzlab_feat::study::{self, LinkOpts};

use super::Entry;
use crate::{extract, Outcome};

const SHEET_HELP: &str = "mzlab-cli study sheet: the sample sheet of a study, to fill in.

usage: mzlab-cli study sheet TABLE... [--out PATH]

  TABLE...    the result tables (CSV or TSV): one column per sample, or `sample` and `value` columns
  --out PATH  write there instead of the standard output
One line per sample column of each table: fill in sample_id (the same ID in every table for the same sample) and, if they apply, subject_id, group, time,
batch and unit. Delete or leave empty the lines that are not samples.
exit: 0 done; 2 usage; 3 a file is no table; 4 a file is missing; 6 --out cannot be written

example: mzlab-cli study sheet metabolites.csv lipids.csv --out samples.csv";

const JOIN_HELP: &str = "mzlab-cli study join: several tables of one study joined by sample ID, with what is missing or conflicts.

usage: mzlab-cli study join TABLE... --samples SHEET.csv [--json] [--out PATH]

  TABLE...         the tables the sheet names in its column `layer` (the file name)
  --samples SHEET  the sheet of `study sheet`, filled in
  --json           study/1: samples, tables, missing values, conflicting and look-alike IDs, batch against group
  --out PATH       write there instead of the standard output
Without --json: CSV, one line per sample, table and feature (batch, unit, confidence, replicates); an empty value is no value, 0 is a measured zero.
Nothing is matched by guess; replicates of one sample in one table are averaged.
exit: 0 done; 2 usage; 3 the sheet or a table cannot be used; 4 a file is missing; 6 --out cannot be written

example: mzlab-cli study join metabolites.csv lipids.csv --samples samples.csv --json";

const LINKS_HELP: &str = "mzlab-cli study links: which features of two tables of one study move together, over the samples they share.

usage: mzlab-cli study links TABLE... --samples SHEET.csv [--adjust LIST] [--alpha A] [--min-samples N] [--permutations N] [--seed N] [--json] [--out PATH]

  --adjust LIST      what is removed first: batch, group, subject (comma separated) or none (default batch). subject = paired samples of one subject
  --alpha A          false discovery rate asked, Benjamini-Hochberg over all tests (0.05)
  --min-samples N    fewest shared samples of a pair (8)
  --permutations N   shuffled copies as a control (20; fewer on large tables)
  --seed N           seed of the shuffles (1)
  --json             study/1: the audit of `study join` and the associations; tests, found, found in each shuffled copy
Spearman r and p, q. Without --json: CSV of the pairs, strongest first, at most 5000. An association is not a cause.
NOT VALIDATED: the checks on two external public studies failed. The JSON (associations.external_validation) and the CSV (column external_validation) say it.
exit: 0 done; 2 usage; 3 the sheet or a table cannot be used, or more than 2000000 pairs; 4 a file is missing; 6 --out cannot be written

example: mzlab-cli study links metabolites.csv proteins.csv --samples samples.csv --adjust batch,subject --json";

fn files(paths: &[String]) -> Result<Vec<(String, Vec<u8>)>, Outcome> {
    paths
        .iter()
        .map(|p| {
            let name = Path::new(p).file_name().unwrap_or(p.as_ref());
            let bytes = std::fs::read(p)
                .map_err(|e| Outcome::fail_error(&crate::error_text::unread(p, &e)))?;
            Ok((name.to_string_lossy().into_owned(), bytes))
        })
        .collect()
}

fn refused(e: &Error) -> Outcome {
    let mut o = Outcome::fail_error(e);
    if e.key.starts_with("err.study.") {
        o.code = crate::exit::INTEGRITY;
    }
    o
}

fn answer(body: String, json: bool, out: &Option<std::path::PathBuf>) -> Outcome {
    let body = if json {
        let open = body.trim_end().strip_suffix('}').unwrap_or(&body);
        format!("{open},{}}}\n", crate::citation::member())
    } else {
        body
    };
    crate::emit(body, out)
}

/// The names of the flags of `study links` and the option each one is.
const OPTS: [(&str, &str); 5] = [
    ("--adjust", "adjust"),
    ("--alpha", "alpha"),
    ("--min-samples", "min"),
    ("--permutations", "permutations"),
    ("--seed", "seed"),
];

/// The options of the flags; a value out of range is a usage error.
fn options(p: &extract::Parsed) -> Result<LinkOpts, Outcome> {
    let opts: Vec<String> = OPTS
        .iter()
        .filter_map(|(flag, name)| p.get(flag).map(|v| format!("{name}={v}")))
        .collect();
    LinkOpts::parse(&opts.join("&")).map_err(|e| {
        let mut o = Outcome::fail_error(&e);
        o.code = crate::exit::USAGE;
        o
    })
}

fn run(op: &str, help: &str, args: Vec<String>) -> Outcome {
    let json = args.iter().any(|a| a == "--json");
    let mut valued = vec!["--out"];
    if op != "sheet" {
        valued.push("--samples");
    }
    if op == "links" {
        valued.extend(OPTS.iter().map(|o| o.0));
    }
    let p = match extract::parse(args, &valued, &[]) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{help}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    if p.pos.is_empty() {
        return crate::emit::usage(&format!("study {op} needs at least one table"));
    }
    let tables = match files(&p.pos) {
        Ok(t) => t,
        Err(o) => return o,
    };
    let tables: Vec<(&str, &[u8])> = tables.iter().map(|f| (&f.0[..], &f.1[..])).collect();
    if op == "sheet" {
        return match study::route("sheet", "", &tables) {
            Ok(b) => crate::emit(String::from_utf8_lossy(&b).into_owned(), &p.out()),
            Err(e) => refused(&e),
        };
    }
    let Some(sheet) = p.get("--samples") else {
        return crate::emit::usage(&format!("study {op} needs --samples SHEET.csv"));
    };
    let sheet = match files(&[sheet.to_string()]) {
        Ok(mut s) => s.remove(0).1,
        Err(o) => return o,
    };
    let options = match options(&p) {
        Ok(o) => o,
        Err(o) => return o,
    };
    let joined = match study::open(&tables, &sheet) {
        Ok(j) => j,
        Err(e) => return refused(&e),
    };
    let body = if op == "join" {
        if json {
            joined.json()
        } else {
            joined.csv()
        }
    } else {
        match study::links(&joined, &options) {
            Ok(found) if json => found.json(&joined),
            Ok(found) => found.csv(&joined),
            Err(e) => return refused(&e),
        }
    };
    answer(body, json, &p.out())
}

pub(crate) static TABLE: &[Entry] = &[
    Entry::new(
        "study sheet",
        "mzlab-cli study sheet TABLE... [--out PATH]   sample sheet of a study",
        |args| run("sheet", SHEET_HELP, args),
    )
    .exits(&[0, 2, 3, 4, 6]),
    Entry::new(
        "study join",
        "mzlab-cli study join TABLE... --samples SHEET.csv [--json] [--out PATH]   join analyses by sample",
        |args| run("join", JOIN_HELP, args),
    )
    .schema("study/1")
    .exits(&[0, 2, 3, 4, 6]),
    Entry::new(
        "study links",
        "mzlab-cli study links TABLE... --samples SHEET.csv [--adjust LIST] [--json]   associations between analyses (failed external validation)",
        |args| run("links", LINKS_HELP, args),
    )
    .schema("study/1")
    .exits(&[0, 2, 3, 4, 6]),
];
