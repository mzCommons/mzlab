//! `mzlab-cli search peptides FILE --fasta F`: the peptides of a FASTA file in the MS2 spectra of a run. The answer is that of `/api/pepsearch`
//! (`mzlab_core::pepsearch::route`, the same function as the site and the app).

use std::path::PathBuf;

use mzlab_core::error::Error;
use mzlab_core::pepsearch::route::Proteins;
use mzlab_core::routes::Query;

use crate::extract::{self, Parsed};
use crate::Outcome;

pub const HELP: &str = "mzlab-cli search peptides: the peptides of a FASTA file in the MS2 spectra of a data-dependent run, with error rates.

usage: mzlab-cli search peptides FILE --fasta F [--set NAME=VALUE...] [--threads N] [--sample ID] [--format json|csv] [--out PATH]

  FILE                 a run in any format mzLab opens
  --fasta F            the proteins, plain or .gz. The search makes its own decoys: entries that are decoys already are left out
  --set enzyme=NAME    trypsin (default), trypsin/p, lys-c, arg-c, glu-c, asp-n, chymotrypsin
  --set missed=N       cuts the enzyme may have missed (default 2)
  --set length=A-B     residues of a peptide (default 7-50)
  --set fixed=RULES    modifications always there (default Carbamidomethyl@C). RULES: NAME@SITES with ; between them, or none
  --set variable=RULES modifications that may be there (default 'Oxidation@M;Acetyl@protein:N-term'), such as Phospho@S,T,Y
  --set maxvar=N       variable modifications on one peptide (default 2, at most 4)
  --set prec=T         precursor tolerance, such as 10ppm or 0.5Da (default 10ppm; 0.5Da when the survey scans are at unit resolution)
  --set frag=T         fragment tolerance (default 20ppm; 0.5Da when the MS2 scans are at unit resolution)
  --set isotopes=N     the selected peak may be up to N 13C above the first (default 2)
  --set charges=A-B    tried when the file does not say the charge (default 2-4)
  --set series=LIST    fragment series (default b,y)
  --set depth=N        tallest peaks used in each 100 m/z (default 8)
  --set minions=N      ions a match needs (default 4)
  --set q=RATE         the highest error rate listed (default 0.01)
  --set decoys=1       list the decoys too
  --set table=peptides with --format csv: one line for each peptide, not for each spectrum
  --threads N          default all the processors; the answer does not change
  --sample ID          the sample of a file that holds several
  --format csv         a table instead of the JSON
  --out PATH           write there instead of the standard output

One NAME=VALUE for each --set.
output  peptide-search/1: settings and counts, then `peptides` (each sequence once, with its error rate) and `matches` (each spectrum, with its own).
        q is (decoys + 1) / targets, so fewer than 100 matches cannot reach 0.01. Sites with equal chances: the modification is on one of them.
Not searched, and counted: negative scans, wide windows (DIA), scans without a precursor.
exit codes: 0 ok, 1 no MS2 scans or no peptide from these proteins, 2 usage, 4 a file missing or unreadable, 5 a sample the file does not have, 6 the output cannot be written";

const NAMES: [&str; 16] = [
    "enzyme", "missed", "length", "fixed", "variable", "maxvar", "prec", "frag", "isotopes",
    "charges", "series", "depth", "minions", "q", "decoys", "table",
];

struct Ask {
    file: PathBuf,
    fasta: PathBuf,
    sample: Option<u32>,
    threads: usize,
    query: Query,
    out: Option<PathBuf>,
}

fn read(p: &Parsed) -> Result<Ask, String> {
    let [file] = p.pos.as_slice() else {
        return Err("search peptides takes one file".into());
    };
    let file = PathBuf::from(file);
    let fasta = p.get("--fasta").ok_or("search peptides needs --fasta")?;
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
        sample: p.sample(&file)?,
        fasta: fasta.into(),
        file,
        threads,
        query: Query(q),
        out: p.out(),
    })
}

pub fn run(args: Vec<String>) -> Outcome {
    let valued = [
        "--fasta",
        "--set",
        "--threads",
        "--sample",
        "--format",
        "--out",
    ];
    let ask = match extract::parse(args, &valued, &[]) {
        Ok(Some(p)) => read(&p),
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => Err(e),
    };
    let ask = match ask {
        Ok(a) => a,
        Err(e) => return Outcome::fail(&e),
    };
    let done = extract::with_tmp("pepsearch", |tmp| {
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
        let mut s = extract::open_sample(&ask.file, ask.sample, tmp)?;
        let mut told = 0;
        let mut step = |done: usize, all: usize| {
            // a line every tenth of the work
            let tenth = (done * 10).checked_div(all).unwrap_or(10);
            if tenth > told {
                told = tenth;
                eprintln!("search peptides: {done} of {all} spectra");
            }
            true
        };
        let t = s
            .routes
            .peptide_search(&ask.query, &proteins, ask.threads, &mut step)?;
        Ok((t, s.note))
    });
    match done {
        Err(e) => crate::sample_select::fail(&e),
        Ok((mut t, note)) => {
            if !t.ends_with('\n') {
                t.push('\n');
            }
            let mut o = crate::emit(t, &ask.out);
            if o.code == 0 {
                o.stderr += &note;
            }
            o
        }
    }
}

#[cfg(test)]
#[path = "peptide_search_cmd_tests.rs"]
mod tests;
