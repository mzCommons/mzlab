//! `mzlab-cli quant proteins`: the proteins of one or more data-dependent runs and how much of each there is in every run. The work is that of
//! `mzlab_core::proteins`, the same functions as the site and the app; here the files are opened and the exports written.

use std::path::PathBuf;

use mzlab_core::error::{Error, Result};
use mzlab_core::pepsearch::route::Proteins;
use mzlab_core::proteins::{table, Results, Study};
use mzlab_core::routes::Query;

use crate::extract::{self, Parsed};
use crate::sample_select::members::{told_apart, Picked};
use crate::Outcome;

pub const HELP: &str = "mzlab-cli quant proteins: the protein groups of data-dependent runs, with their error rate and their amount in every run, without labels.

usage: mzlab-cli quant proteins FILE... --fasta F [--set NAME=VALUE...] [--sample LIST] [--threads N] [--format json|csv] [--out PATH] [--mzid PATH] [--mztab PATH]

  FILE...              the runs, in any format mzLab opens. One run is one sample: fractions of a sample are not joined
  --fasta F            the proteins, plain or .gz. The search makes its own decoys
  --set protq=RATE     the highest error rate of the protein groups listed (default 0.01)
  --set normalize=none keep the areas as they are. The default, median, brings the runs to the same level: it assumes that most proteins do not change
  --set common=N       peptide ions two runs must share to be compared (default 1)
  --set NAME=VALUE     any setting of the peptide search, such as variable=Oxidation@M or frag=0.5Da: see `mzlab-cli search peptides --help`
  --set table=ions     with --format csv: one line for each peptide ion, not for each protein group
  --sample LIST        the samples to read in a file with several, such as 1,3-5 (default: the first)
  --threads N          default all the processors; the answer does not change
  --format csv         a table instead of the JSON: the numbers of each run are columns, a missing amount is empty
  --out PATH           write there instead of the standard output
  --mzid PATH          write an mzIdentML 1.2 file too: peptides, sites and protein groups, no amounts
  --mztab PATH         write an mzTab 1.0 file for proteomics too: groups, peptide ions and spectra, with the amounts

One NAME=VALUE for each --set.
output  protein-quant/1: `runs`, `proteins` (groups that share all their peptides are one, `explained` are proteins that other groups explain) and `ions`.
        `abundance` can be compared between runs; `sum` depends on which peptides were found. null is not measured, never zero.
        q is (decoys + 1) / targets, so a list of fewer than 100 groups needs a protq above 0.01.
exit codes: 0 ok, 1 no MS2 scans or no peptide from these proteins, 2 usage, 4 a file missing or unreadable, 5 a sample the file does not have, 6 an output cannot be written";

/// The settings of the peptide search that change what is found, then the ones of the proteins.
const NAMES: [&str; 19] = [
    "enzyme",
    "missed",
    "length",
    "fixed",
    "variable",
    "maxvar",
    "prec",
    "frag",
    "isotopes",
    "charges",
    "series",
    "depth",
    "minions",
    "q",
    "protq",
    "normalize",
    "common",
    "purity",
    "reference",
];

struct Ask {
    fasta: PathBuf,
    threads: usize,
    query: Query,
    /// The table of the CSV; none for the JSON.
    table: Option<String>,
}

fn read(p: &Parsed) -> std::result::Result<Ask, String> {
    let fasta = p.get("--fasta").ok_or("quant proteins needs --fasta")?;
    let (mut q, mut table) = (vec![], None);
    for one in p.all("--set") {
        match one.split_once('=').map(|(k, v)| (k.trim(), v.trim())) {
            Some(("table", v)) if v == "proteins" || v == "ions" => table = Some(v.to_string()),
            Some((k, v)) if NAMES.contains(&k) => q.push((k.into(), v.into())),
            _ => return Err(format!("--set does not take {one}; see --help")),
        }
    }
    let table = match (p.csv()?, table) {
        (true, t) => Some(t.unwrap_or("proteins".into())),
        (false, None) => None,
        (false, Some(_)) => return Err("--set table is for --format csv".into()),
    };
    if let Some(label) = p.get("--label") {
        q.push(("label".into(), label.into()));
    }
    // the tables of the label travel with the settings: the site and the app send them the same way
    for (flag, name) in [("--design", "design"), ("--impurities", "impurities")] {
        if let Some(path) = p.get(flag) {
            let bytes = std::fs::read(path).map_err(|e| format!("{flag} {path}: {e}"))?;
            q.push((name.into(), mzlab_core::csv_safe::decoded(&bytes).into_owned()));
        }
    }
    let all = std::thread::available_parallelism().map_or(1, |n| n.get());
    let threads = match p.get("--threads").map(str::parse::<usize>) {
        None => all,
        Some(Ok(n)) if (1..=256).contains(&n) => n,
        Some(_) => return Err("--threads takes a number from 1 to 256".into()),
    };
    Ok(Ask {
        fasta: fasta.into(),
        threads,
        query: Query(q),
        table,
    })
}

fn study(ask: &Ask, picked: &[Picked]) -> Result<Results> {
    let bytes = std::fs::read(&ask.fasta).map_err(|e| {
        Error::new("err.cli.file")
            .with("path", ask.fasta.display())
            .with("detail", e.to_string())
    })?;
    let name = ask.fasta.file_name().unwrap_or_default().to_string_lossy();
    let proteins = Proteins {
        name: &name,
        bytes: &bytes,
    };
    let mut study = Study::new(&ask.query, &proteins)?;
    let paths: Vec<PathBuf> = picked.iter().map(|m| m.path.clone()).collect();
    let names = (picked.iter()).map(Picked::name).collect();
    let names = told_apart(&paths, names);
    for (k, (m, name)) in picked.iter().zip(names).enumerate() {
        eprintln!("quant proteins: run {} of {}, {name}", k + 1, picked.len());
        extract::with_tmp("proteins", |tmp| {
            let mut s = extract::open_sample(&m.path, m.id, tmp)?;
            study.add(&name, &mut s.routes, ask.threads, &mut |_, _| true)
        })?;
    }
    study.finish()
}

pub fn run(args: Vec<String>) -> Outcome {
    let valued = [
        "--fasta",
        "--label",
        "--design",
        "--impurities",
        "--set",
        "--sample",
        "--threads",
        "--format",
        "--out",
        "--mzid",
        "--mztab",
    ];
    let p = match extract::parse(args, &valued, &[]) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let ask = match read(&p) {
        Ok(a) => a,
        Err(e) => return Outcome::fail(&e),
    };
    let made = super::panel_cmd::runs(&p, "quant proteins")
        .and_then(|(picked, said)| Ok((study(&ask, &picked)?, said)));
    let (found, said) = match made {
        Ok(m) => m,
        Err(e) if e.key.starts_with("err.sample.") => return crate::sample_select::fail(&e),
        Err(e) => return Outcome::fail_error(&e),
    };
    for (flag, text) in [
        ("--mzid", Results::mzid as fn(&Results) -> String),
        ("--mztab", Results::mztab),
    ] {
        if let Some(path) = p.get(flag) {
            let o = crate::emit(text(&found), &Some(path.into()));
            if o.code != 0 {
                return o;
            }
        }
    }
    let answer = match &ask.table {
        None => Ok(found.json() + "\n"),
        Some(t) => table::csv(&found.json(), t),
    };
    match answer {
        Ok(text) => {
            let mut o = crate::emit(text, &p.out());
            o.stderr.insert_str(0, &said);
            o
        }
        Err(e) => Outcome::fail_error(&e),
    }
}

#[cfg(test)]
#[path = "protein_cmd_tests.rs"]
mod tests;
