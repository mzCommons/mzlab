//! `mzlab-cli quant proteins`: the proteins of one or more data-dependent runs and how much of each there is in every run. The work is that of
//! `mzlab_core::proteins`, the same functions as the site and the app; here the files are opened and the exports written.

use std::path::{Path, PathBuf};

use mzlab_core::error::{Error, Result};
use mzlab_core::pepsearch::route::Proteins;
use mzlab_core::proteins::{table, Results, Study};
use mzlab_core::routes::Query;

use crate::extract::{self, Parsed};
use crate::sample_select::members::{told_apart, Picked};
use crate::Outcome;

pub const HELP: &str = "mzlab-cli quant proteins: the protein groups of data-dependent runs, with their error rate and their amount in every run, or in every sample of a label.

usage: mzlab-cli quant proteins FILE... --fasta F [--set NAME=VALUE...] [--label NAME [--design CSV] [--impurities CSV]] [--sample LIST] [--threads N] [--format json|csv] [--out PATH] [--mzid PATH] [--mztab PATH]

  FILE...              the runs, in any format mzLab opens. Without a label one run is one sample: its fractions are not joined
  --fasta F            the proteins, plain or .gz. The search makes its own decoys
  --set protq=RATE     the highest error rate of the protein groups listed (default 0.01)
  --set normalize=none keep the areas as they are. The default, median, brings the runs to the same level: it assumes that most proteins do not change
  --set reference=TEXT take that level only from the proteins with this text in their accession, such as _HUMAN
  --set common=N       peptide ions two runs must share to be compared (default 1)
  --set NAME=VALUE     any setting of the peptide search, such as variable=Oxidation@M or frag=0.5Da: see `mzlab-cli search peptides --help`
  --set table=ions     with --format csv: one line for each peptide ion, not for each protein group
  --label NAME         the samples were labelled and mixed: tmt6, tmt10, tmt11, tmtpro16, tmtpro18, itraq4, itraq8 (reporter ions, in MS3 where there are any),
                       or silac: with the heavy forms, such as silac:K8+R10 or silac:K4+R6,K8+R10 (survey scans). The search adds the masses of the label itself
  --design CSV         what is in each channel: columns channel, sample and if wanted file, plex (fractions of one mixture share it) and role (sample, bridge,
                       blank). A bridge is the same material in every mixture: only with it are mixtures compared. A channel without a line is not used
  --impurities CSV     the certificate of the reagent lot: a line for each channel, columns such as -1, +1, -2x13C or the names of channels, in percent. iTRAQ has
                       the table of its maker; TMT is not corrected without one
  --set purity=SHARE   leave out a peptide whose own signal is less than this share of what was measured with it (default 0.5; 0.7 with SILAC)
  --sample LIST        the samples to read in a file with several, such as 1,3-5 (default: the first)
  --threads N          default all the processors; the answer does not change
  --format csv         a table instead of the JSON: the numbers of each run or sample are columns, a missing amount is empty
  --out PATH           write there instead of the standard output
  --mzid PATH          write an mzIdentML 1.2 file too: peptides, sites and protein groups, no amounts
  --mztab PATH         write an mzTab 1.0 file for proteomics too: groups, peptide ions and spectra, with the amounts

One NAME=VALUE for each --set.
output  protein-quant/1: `runs`, `proteins` (groups that share all their peptides are one, `explained` are proteins that other groups explain) and `ions`.
        `abundance` can be compared between runs; `sum` depends on which peptides were found. null is not measured, never zero.
        With a label the amounts are those of `samples`. Reporters read in MS2 make every ratio smaller than it is; MS3 much less.
        q is (decoys + 1) / targets, so a list of fewer than 100 groups needs a protq above 0.01.
exit codes: 0 ok, 1 no MS2 scans, no peptide from these proteins or reporters at low resolution, 2 usage, 4 a file or table missing or unreadable, 5 a sample the file does not have, 6 an output cannot be written";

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
    design: Option<PathBuf>,
    impurities: Option<PathBuf>,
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
        design: p.get("--design").map(PathBuf::from),
        impurities: p.get("--impurities").map(PathBuf::from),
        table,
    })
}

fn bytes(path: &Path) -> Result<Vec<u8>> {
    std::fs::read(path).map_err(|e| {
        Error::new("err.cli.file")
            .with("path", path.display())
            .with("detail", e.to_string())
    })
}

fn study(ask: &Ask, picked: &[Picked]) -> Result<Results> {
    let fasta = bytes(&ask.fasta)?;
    let mut query = ask.query.clone();
    // the tables of a label travel with the settings, as the site and the app send them
    for (name, path) in [("design", &ask.design), ("impurities", &ask.impurities)] {
        if let Some(path) = path {
            let text = mzlab_core::csv_safe::decoded(&bytes(path)?).into_owned();
            query.0.push((name.into(), text));
        }
    }
    let name = ask.fasta.file_name().unwrap_or_default().to_string_lossy();
    let proteins = Proteins {
        name: &name,
        bytes: &fasta,
    };
    let mut study = Study::new(&query, &proteins)?;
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
