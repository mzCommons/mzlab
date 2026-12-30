//! `mzlab-cli quant dia FILE... (--library L | --fasta F)`: the peptides of a library, or of a FASTA file, in DIA runs. The answer is that of
//! `mzlab_core::pepdia::route`, the same function as the site and the app.

use std::path::{Path, PathBuf};

use mzlab_core::error::{Error, Result};
use mzlab_core::pepdia::route::{extraction, Run};
use mzlab_core::pepsearch::route::Proteins;
use mzlab_core::routes::Query;

use crate::extract::{self, Parsed};
use crate::sample_select::members::{told_apart, Picked};
use crate::Outcome;

pub const HELP: &str = "mzlab-cli quant dia: peptides in data-independent (DIA, SWATH) runs, from a spectral library or a FASTA file, with error rates and areas.

usage: mzlab-cli quant dia FILE... (--library L | --fasta F) [--set NAME=VALUE...] [--sample LIST] [--threads N] [--format json|csv] [--out PATH]

  FILE...              runs of one study, in any format mzLab opens. Together they have one error rate and the same fragments in every run
  --library L          a table of transitions (.tsv, .csv, plain or .gz) with the columns of OpenSWATH, DIA-NN, Spectronaut or PeakView
  --fasta F            the proteins, plain or .gz, when there is no library: each run shows the fragments, then all the runs are read with them
  --set frag=N         widest fragment tolerance, ppm (default 20). The run narrows it
  --set prec=N         widest precursor tolerance, ppm (default 15)
  --set q=RATE         the highest error rate (default 0.01, at most 0.1)
  --set protq=RATE     the highest error rate of the protein groups (default 0.01)
  --set normalize=NAME median (default): the runs are brought to the same level before the proteins are compared, if most do not change; none
  --set common=N       precursors two runs must share to compare a protein (default 1)
  --set table=NAME     with --format csv: precursors (default, a column for each run), proteins, runs (a line for each run, with the areas of the
                       fragments) or library (the precursors found, to read other runs with)
 With --fasta only:
  --set enzyme=NAME    trypsin (default), trypsin/p, lys-c, arg-c, glu-c, asp-n, chymotrypsin
  --set missed=N       cuts the enzyme may have missed (default 1)
  --set length=A-B     residues of a peptide (default 7-30)
  --set fixed=RULES    modifications always there (default Carbamidomethyl@C). RULES: NAME@SITES with ; between them, or none
  --set variable=RULES modifications that may be there (default 'Oxidation@M;Acetyl@protein:N-term')
  --set maxvar=N       variable modifications on one peptide (default 1)
  --set charges=A-B    charges of the precursors (default 2-3)
  --sample LIST        the samples to read in a file with several, such as 1,3-5 (default: the first)
  --threads N          default all the processors; the answer does not change
  --format csv         a table instead of the JSON
  --out PATH           write there instead of the standard output

One NAME=VALUE for each --set.
output  peptide-dia/1: the source, the settings, the runs, then `precursors`: error rates, fragments and, for each run, time, quantity and areas.
        quantity is the sum of the same 3 fragments in every run, without what other peptides add; null where the precursor is not accepted.
        `proteins`: the groups the peptides prove, their error rate and their abundance in each run.
Not read: ion mobility, MS2 at unit resolution, windows that move during the run.
exit codes: 0 ok, 1 no DIA windows or no peptide to look for, 2 usage, 4 a file missing or unreadable, 5 a sample the file does not have, 6 the output cannot be written";

const NAMES: [&str; 14] = [
    "protq",
    "normalize",
    "common",
    "frag",
    "prec",
    "q",
    "table",
    "enzyme",
    "missed",
    "length",
    "fixed",
    "variable",
    "maxvar",
    "charges",
];

struct Ask {
    known: PathBuf,
    library: bool,
    threads: usize,
    query: Query,
}

fn read(p: &Parsed) -> std::result::Result<Ask, String> {
    let (known, library) = match (p.get("--library"), p.get("--fasta")) {
        (Some(l), None) => (l, true),
        (None, Some(f)) => (f, false),
        _ => return Err("quant dia needs one of --library and --fasta".into()),
    };
    let mut q = vec![];
    for one in p.all("--set") {
        match one.split_once('=').map(|(k, v)| (k.trim(), v.trim())) {
            Some((k, v)) if NAMES.contains(&k) => q.push((k.into(), v.into())),
            _ => return Err(format!("--set does not take {one}; see --help")),
        }
    }
    if p.csv()? {
        q.push(("format".into(), "csv".into()));
    }
    let all = std::thread::available_parallelism().map_or(1, |n| n.get());
    let threads = match p.get("--threads").map(str::parse::<usize>) {
        None => all,
        Some(Ok(n)) if (1..=256).contains(&n) => n,
        Some(_) => return Err("--threads takes a number from 1 to 256".into()),
    };
    Ok(Ask {
        known: known.into(),
        library,
        threads,
        query: Query(q),
    })
}

fn answer(ask: &Ask, picked: &[Picked], tmp: &Path) -> Result<String> {
    let bytes = std::fs::read(&ask.known).map_err(|e| {
        Error::new("err.cli.file")
            .with("path", ask.known.display())
            .with("detail", e.to_string())
    })?;
    let fasta = mzlab_core::pepdia::route::is_fasta(&bytes)?;
    if fasta == ask.library {
        return Err(match ask.library {
            true => Error::new("err.pepdia.column").with("column", "peptide"),
            false => Error::new("err.pepsearch.fasta"),
        });
    }
    let paths: Vec<PathBuf> = picked.iter().map(|m| m.path.clone()).collect();
    let names = picked.iter().map(Picked::name).collect();
    let mut runs = vec![];
    for (k, (m, name)) in picked.iter().zip(told_apart(&paths, names)).enumerate() {
        let own = tmp.join(k.to_string());
        std::fs::create_dir_all(&own).map_err(extract::io)?;
        let routes = extract::open_sample(&m.path, m.id, &own)?.routes;
        runs.push(Run { name, routes });
    }
    let name = ask.known.file_name().unwrap_or_default().to_string_lossy();
    let known = Proteins {
        name: &name,
        bytes: &bytes,
    };
    let mut told = 0;
    let mut step = |done: f64| {
        // a line every tenth of the work
        let tenth = (done * 10.0) as usize;
        if tenth > told {
            told = tenth;
            eprintln!("quant dia: {}0 %", tenth.min(10));
        }
        true
    };
    extraction(&mut runs, &ask.query, &known, ask.threads, &mut step)
}

pub fn run(args: Vec<String>) -> Outcome {
    let valued = [
        "--library",
        "--fasta",
        "--set",
        "--threads",
        "--sample",
        "--format",
        "--out",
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
    let made = crate::plain::panel_cmd::runs(&p, "quant dia").and_then(|(picked, said)| {
        let text = extract::with_tmp("pepdia", |tmp| answer(&ask, &picked, tmp))?;
        Ok((text, said))
    });
    match made {
        Err(e) => crate::sample_select::fail(&e),
        Ok((mut text, said)) => {
            if !text.ends_with('\n') {
                text.push('\n');
            }
            let mut o = crate::emit(text, &p.out());
            if o.code == 0 {
                o.stderr.insert_str(0, &said);
            }
            o
        }
    }
}

#[cfg(test)]
#[path = "quant_dia_cmd_tests.rs"]
mod tests;
