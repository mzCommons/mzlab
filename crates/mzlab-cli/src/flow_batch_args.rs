//! The arguments of `flow batch`, which `flow sweep` takes too.

use std::path::PathBuf;

use mzlab_core::flow::auto::Options;

use super::super::{flow_facts as facts, flow_tp_args as tp_args};
use super::{own, page};
use crate::flow_out::limit;

pub(super) const HELP: &str = "mzlab-cli flow batch: runs the Flow button on many files, group by group (flowbatch/1).

usage: mzlab-cli flow batch FILE... --out DIR [--sample LIST] [--preset P] [--polarity P] [--file-role FILE=ROLE]... [--file-time FILE=MIN]...
                            [--lib FILE]... [--suspects FILE]... [--lists FILE]... [--set INSTANCE.NAME=VALUE]... [--plan GROUP=FILE]... [--workers N] [--budget-mb N] [--tp MOLECULE [--tp-adduct A] [--tp-max N] [--tp-profile P] [--tp-phase PH] [--tp-column TEXT] [--tp-gradient T:B;...] [--tp-confirmed] [--tp-n N [--tp-unit F] [--tp-ends P] [--tp-loss M]]] [--max-runtime TIME]
                            [--fresh] [--dry-run] [--json] [--progress text|jsonl]

  FILE...          the files to process; they are split into groups as `flow auto` does (LC method, polarity, resolution, acquisition)
  --out DIR        DIR/<group>/run is the run folder of each group (the files of the steps, prov.json, report.json); DIR/batch.json is the answer
  --sample LIST    of a file with several samples (.wiff), only these ids (1,3,5 or 2-4); default all, each one an input NAME@ID and a column of the table
  --preset P       auto (default), q1, mrm, hrms or dia
  --polarity P     pos or neg: your answer for the files that declare no polarity (left out as unknown_polarity without it); the others keep theirs
  --file-role F=R  the role of the file F (repeatable), it wins over its name: sample, t0, blank, dark, qc, pool, std, calibration or infusion; NAME@ID for one
                   sample of a .wiff, NAME for all of them
  --file-time F=M  the sampling time of the sample F in minutes (repeatable), it wins over its name; 0 is the time zero, none takes the time away
  --lib FILE       a spectral library for the MS2 match (repeatable)
  --suspects FILE  a suspect list (.mzsus or CSV) to search by mass in the HR groups (repeatable); a CSV row with smiles *CC* and n 3-12 is a polymer
  --lists FILE     the regulatory lists (normative.mzsus, then the lists you imported) to look up the compounds --lib names, by InChIKey (repeatable)
  --set I.N=V      your value for a parameter of the plan; it wins over the preset and over the estimates
  --plan G=FILE    group G runs your plan (mzflow/2) as it is, not the automatic one; its other inputs (samples.json, parent.json, libraries, suspect lists) are read beside it,
                   as `flow auto --out DIR` writes them. --set does not change it. A file of the group that the plan does not read is left out
  --tp MOLECULE    the TP chain of one molecule, as `flow auto --tp`
  --tp-adduct A    the adduct of its products (default: by the polarity of the group)
  --tp-max N       formulas kept per generation (default 200)
  --tp-profile P   the set of reactions: photocatalysis (default), metabolism_I_II, nitrate_photolysis, chlorination or ozonation; join sets with + (photocatalysis+chlorination)
  --tp-phase PH    how the column separates, to read the RT shift of a product as more or less polar: auto (default: the column text, else the gradient, else unknown), reversed (later = less polar), hilic (later = more polar), other or unknown (the RT judges no product)
  --tp-column TEXT  the column as the method names it (BEH C18, ZIC-HILIC): with phase auto it names the phase
  --tp-gradient G  the %B of the organic channel as T:B pairs, minutes ascending (0:5;10:95): checks the phase, changes no result
  --tp-confirmed   the roles and times of the files are confirmed: the kinetics step is planned
  --tp-n N         the molecule is a polymer with chains of this length (5 or 3-8), as in `flow auto`
  --tp-unit F      the repeat unit as a formula (C2H3Cl), when MOLECULE is a name
  --tp-ends P      the two ends of a chain, as H/OH;H/acid
  --tp-loss M      a molecule a chain may lose: HCl or HCl:5
  --workers N      threads of each group (default: the cores but one, 1 to 4); the outputs do not depend on it
  --budget-mb N    working memory of the alignment in MB (default: a share of the RAM)
  --max-runtime T  stop starting jobs after T (90s, 20m, 2h) in the whole batch: the groups and files not reached are `not processed`; exit 9
  --fresh          compute every step again
  --dry-run        the plans, their check and the memory budget, no file written
  --json           the flowbatch/1 document on stdout; without it, one line per group and one per file that failed
  --progress jsonl  one JSON line per job on stderr, as `flow run`; a finished step that makes a table to read while the batch
                   runs has `partial`: {\"stage\": groups, products or dig, \"file\": its path, under --out}. Partial rows are not the final result

A file whose job fails (an unreadable or corrupt file) is named with its step and the key of the error, and the group goes on without it: state `partial`, with
the table of the other files. It is `partial` too, with its table, when only the search of --tp fails (a molecule absent from the files). Run the same command again to retry: the finished work comes from the cache, only the missing files and the alignment they change
are done again. A group with one file has no RT correction and nothing to fill; its table has the same columns.
When two HR groups differ only by the polarity, DIR/pairs/<positive>_<negative>.csv lists the compounds seen in both (`table pair` at its defaults), `pairs` of the answer. Cancel is --max-runtime or Ctrl-C: the jobs that
run finish, no new one starts, the memory is freed and the next run resumes.
exit codes: 0 every group complete, 1 a file or a group failed (the rest is written), 2 usage, 3 a plan fails the check, 4 a file is unreadable, 5 --tp molecule not usable, 6 cannot write, 9 time limit";

pub(super) struct Args {
    pub(super) files: Vec<PathBuf>,
    pub(super) sample: Option<Vec<u32>>,
    pub(super) polarity: Option<i8>,
    pub(super) roles: Vec<(String, String)>,
    pub(super) times: Vec<(String, Option<f64>)>,
    pub(super) libs: Vec<PathBuf>,
    pub(super) suspects: Vec<PathBuf>,
    pub(super) lists: Vec<PathBuf>,
    pub(super) opts: Options,
    pub(super) plans: Vec<own::Pick>,
    pub(super) out: Option<PathBuf>,
    pub(super) workers: usize,
    pub(super) budget_mb: Option<f64>,
    pub(super) max_runtime: Option<f64>,
    /// The clock of `--max-runtime` and its time at the start of the command: reading what the files hold counts too.
    pub(super) clock: limit::Clock,
    pub(super) start: f64,
    pub(super) fresh: bool,
    pub(super) dry: bool,
    pub(super) json: bool,
    /// `--progress jsonl`: the line of each job on stderr is one JSON object.
    pub(super) jsonl: bool,
    /// Set by the page of the app (`page.rs`).
    pub(super) host: Option<page::Host>,
    /// The output folders of other batches whose finished steps count as done (the kept runs of the page).
    pub(super) lent: Vec<PathBuf>,
}

impl Args {
    /// The files given with this option.
    fn kind(&mut self, option: &str) -> &mut Vec<PathBuf> {
        match option {
            "--lib" => &mut self.libs,
            "--suspects" => &mut self.suspects,
            _ => &mut self.lists,
        }
    }
}

/// The number of `--budget-mb`.
fn megabytes(word: &str) -> Result<f64, String> {
    word.parse()
        .ok()
        .filter(|&n: &f64| n.is_finite() && n > 0.0)
        .ok_or(format!("--budget-mb {word}: not a positive number"))
}

/// The word of `--progress`: true for JSONL.
fn jsonl(word: &str) -> Result<bool, String> {
    match word {
        "text" => Ok(false),
        "jsonl" => Ok(true),
        p => Err(format!("--progress {p}: expected text or jsonl")),
    }
}

pub(super) fn args_of(args: Vec<String>) -> Result<Args, String> {
    let clock = limit::wall();
    let mut a = Args {
        files: vec![],
        sample: None,
        polarity: None,
        roles: vec![],
        times: vec![],
        libs: vec![],
        suspects: vec![],
        lists: vec![],
        opts: Options {
            preset: "auto".into(),
            ..Options::default()
        },
        plans: vec![],
        out: None,
        workers: crate::flow::live::default_workers(),
        budget_mb: None,
        max_runtime: None,
        start: clock(),
        clock,
        fresh: false,
        dry: false,
        json: false,
        jsonl: false,
        host: None,
        lent: Vec::new(),
    };
    let mut it = args.into_iter();
    while let Some(x) = it.next() {
        let mut value = |what: &str| it.next().ok_or(format!("{x} needs {what}"));
        match x.as_str() {
            "--json" => a.json = true,
            "--dry-run" => a.dry = true,
            "--progress" => a.jsonl = jsonl(&value("text or jsonl")?)?,
            "--fresh" => a.fresh = true,
            "--sample" => {
                let ids = crate::sample_select::parse(&value("ids as 1,3 or 2-4")?);
                a.sample = Some(ids.map_err(|e| crate::error_text::human_error(&e))?);
            }
            "--preset" => a.opts.preset = value("a preset")?,
            "--polarity" => a.polarity = Some(facts::polarity_word(&value("pos or neg")?)?),
            "--file-role" => a.roles.push(facts::role_word(&value("FILE=ROLE")?)?),
            "--file-time" => a.times.push(facts::time_word(&value("FILE=MINUTES")?)?),
            f @ ("--lib" | "--suspects" | "--lists") => a.kind(f).push(value("a file")?.into()),
            "--set" => a.opts.sets.push(value("INSTANCE.NAME=VALUE")?),
            "--plan" => a.plans.push(own::pick(&value("GROUP=FILE")?)?),
            "--out" => {
                let folder = value("a folder")?;
                if folder.is_empty() || folder.starts_with("--") {
                    return Err("--out needs a folder".into());
                }
                a.out = Some(PathBuf::from(folder));
            }
            "--workers" => {
                let n = value("a number")?;
                a.workers = n
                    .parse()
                    .ok()
                    .filter(|&n| n > 0)
                    .ok_or(format!("--workers {n}: not a positive number"))?;
            }
            "--budget-mb" => a.budget_mb = Some(megabytes(&value("a number of MB")?)?),
            "--max-runtime" => a.max_runtime = Some(limit::parse(&value("a time as 90s, 20m")?)?),
            f if f.starts_with("--tp") => {
                let word = || it.next().ok_or(format!("{f} needs a value"));
                tp_args::flag(&mut a.opts, f, word)
                    .unwrap_or_else(|| Err(format!("unknown option {f}")))?;
            }
            s if s.starts_with('-') => return Err(format!("unknown option {s}")),
            _ => a.files.push(PathBuf::from(x)),
        }
    }
    if a.files.is_empty() {
        return Err("flow batch needs at least one file".into());
    }
    if a.out.is_none() && !a.dry {
        return Err("--out DIR is needed (or --dry-run)".into());
    }
    Ok(a)
}
