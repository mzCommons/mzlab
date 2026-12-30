//! `mzlab-cli estimate FILE... --optimize [--files N] [--budget TIME] [--weights NAME=N,...]`: detection and alignment on a subset of the files for a small
//! grid of values around the measured ones, each table scored by the components of `estimate_opt_score`. Every trial is printed, ranked, with its
//! components; the best one as `--set` lines. Nothing is applied. The trials run one after the other (the files of a trial in parallel, results in file
//! order), so the answer is the same for any number of workers; `--budget` stops between trials.

use std::path::PathBuf;

use mzlab_core::budget::MemBudget;
use mzlab_core::error::{Error, Result};
use mzlab_feat::store::Slice;
use mzlab_ops::run::feat::run;

use crate::flow_out::limit as flow_limit;
use crate::{extract, open, Outcome};
use mzlab_feat::estimate_opt::{
    self as opt, grid, params_text, parts, render, roles_of, subset, Center, Parts, Run, Trial,
    Weights, DEFAULT_FILES, RULE,
};

/// One trial: detection of the subset, alignment, the components of the table.
fn run_trial(files: &[PathBuf], idxs: &[PathBuf], roles: &[String], t: &Trial) -> Result<Parts> {
    let labels = vec![String::new(); files.len()];
    let (recipe, peaks, weak) = crate::par::detect_indexed(files, &labels, idxs, &params_text(t))?;
    let mut series = crate::par::Series(peaks, weak);
    let mut table = Vec::new();
    let budget = MemBudget::mb(mzlab_core::budget_auto::native_auto_mb());
    run::align_to_par(
        &mut series,
        &budget,
        &recipe,
        &|k| open(&idxs[k]),
        &mut table,
    )?;
    let (aligned, _) = mzlab_feat::store::read_table_from(&mut Slice(&table), table.len() as u64)?;
    Ok(parts(&aligned, roles))
}

/// The measured values of the subset, from the aggregate `estimate/1` of its files.
fn center_of(files: &[PathBuf]) -> Result<Center> {
    let doc =
        super::estimate_of_files(files).ok_or_else(|| Error::new("err.cli.estimate.optCenter"))?;
    opt::center_of(&doc)
}

/// The usage error of an option, as `err.cli.usage` says it.
fn usage(message: impl Into<String>) -> Outcome {
    Outcome::fail_error(&Error::new("err.cli.usage").with("message", message.into()))
}

/// The options of the run: the files in the subset, the weights and the time limit in seconds, or the usage error.
fn options(p: &extract::Parsed) -> std::result::Result<(usize, Weights, Option<f64>), String> {
    let n = p.get("--files").map_or(Ok(DEFAULT_FILES), |v| {
        v.parse::<usize>()
            .ok()
            .filter(|n| *n >= 1)
            .ok_or(format!("--files takes a whole number from 1, not {v}"))
    })?;
    let weights = p
        .get("--weights")
        .map_or(Ok(Weights::default()), Weights::parse)?;
    let budget = p
        .get("--budget")
        .map(|v| flow_limit::parse_for("--budget", v))
        .transpose()?;
    Ok((n, weights, budget))
}

/// The measured values, the trials done with their components, the size of the grid and whether the limit stopped the run.
type Done = (Center, Vec<(Trial, Parts)>, usize, bool);

/// The trials of the grid on the subset, in order, until the limit.
fn trials_of(sub: &[PathBuf], roles: &[String], limit: Option<&flow_limit::Limit>) -> Result<Done> {
    extract::with_tmp("estimate-opt", |tmp| {
        let idxs: Vec<PathBuf> = (0..sub.len())
            .map(|k| tmp.join(format!("{k}.mzidx")))
            .collect();
        crate::par::index_only(sub, &vec![String::new(); sub.len()], &idxs, "")?;
        let center = center_of(sub)?;
        let (mut done, mut stopped) = (Vec::new(), false);
        let trials = grid(&center);
        for t in &trials {
            // the measured values always run: a budget never leaves the answer without its reference trial
            if limit
                .filter(|_| !done.is_empty())
                .and_then(flow_limit::Limit::expired)
                .is_some()
            {
                stopped = true;
                break;
            }
            eprintln!("trial {} of {}: {}", done.len() + 1, trials.len(), t.label);
            done.push((t.clone(), run_trial(sub, &idxs, roles, t)?));
        }
        Ok((center, done, trials.len(), stopped))
    })
}

pub(super) fn run_optimize(p: &extract::Parsed, files: Vec<PathBuf>, as_json: bool) -> Outcome {
    let (n, weights, budget) = match options(p) {
        Ok(o) => o,
        Err(m) => return usage(m),
    };
    let named: Vec<String> = files
        .iter()
        .map(|f| {
            f.file_name()
                .map_or(String::new(), |s| s.to_string_lossy().into_owned())
        })
        .collect();
    let limit = budget.map(|s| flow_limit::Limit::new(s, flow_limit::wall()));
    let (run, done, stopped) = match solve(&files, &named, n, weights, limit.as_ref()) {
        Ok(m) => m,
        Err(e) => return Outcome::fail_error(&e),
    };
    let answer = render(&run, &done, stopped, as_json);
    let answer = if as_json {
        super::with_citation(&answer)
    } else {
        answer
    };
    let mut o = crate::emit(answer, &p.out());
    if o.code == 0 && stopped {
        o.code = crate::exit::TIMEOUT;
    }
    o
}

/// The run, the trials done and whether the limit stopped it.
type Solved = (Run, Vec<(Trial, Parts)>, bool);

/// The run, the trials done and whether the limit stopped it, for `files` named `named` (their roles come from the names).
fn solve(
    files: &[PathBuf],
    named: &[String],
    n: usize,
    weights: Weights,
    limit: Option<&flow_limit::Limit>,
) -> Result<Solved> {
    let roles = roles_of(named);
    let picked = subset(&roles, n);
    let (sub, sub_roles): (Vec<PathBuf>, Vec<String>) = picked
        .iter()
        .map(|&k| (files[k].clone(), roles[k].clone()))
        .unzip();
    let (center, done, planned, stopped) = trials_of(&sub, &sub_roles, limit)?;
    let run = Run {
        center: (center.floor, center.min_height, center.ppm),
        weights,
        planned,
        subset: picked
            .iter()
            .map(|&k| (named[k].clone(), roles[k].clone()))
            .collect(),
        rule: RULE,
    };
    Ok((run, done, stopped))
}

/// The `estimate-opt/1` answer without its citation, with the default weights and no time limit: the bytes the map feature table shows,
/// for the app (`feat/estimate_opt`), where the files are its open files and `named` the names the page gives them.
pub fn optimize_json(files: &[PathBuf], named: &[String], n: usize) -> Result<String> {
    let (run, done, stopped) = solve(files, named, n, Weights::default(), None)?;
    Ok(render(&run, &done, stopped, true))
}
