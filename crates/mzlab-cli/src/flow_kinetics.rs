//! `quant.kinetics@1`: a first-order rate per ion and series from the areas of fixed RT windows (`quant.targets`), the times of `samples/1` and, when
//! wired, the UV peaks of a reference (`chrom.uv_peaks`) as the injection check. The text is `mzlab_ops::run::table::kinetics::kinetics_text`, shared
//! with the browser (`flowcal`); this file reads and writes the files and fits the ions on a pool of threads. Called by `flow.rs`.

use std::sync::atomic::{AtomicUsize, Ordering};

use mzlab_core::error::Result;
use mzlab_core::flow::Job;
use mzlab_core::step::{DataType, Param, Port, RunsIn, Step};
use mzlab_ops::run::table::kinetics::prepare;
use mzlab_ops::run::table::kinetics_read::{DEFAULT_BOOT, DEFAULT_UV_RT_TOL, DEFAULT_UV_TOL};

use crate::flow::{read_all, read_one, Exec, FileRunner, Made};

pub(crate) const EXECUTORS: &[(&str, Exec)] = &[("quant.kinetics", Exec::Made(kinetics_job))];

/// The descriptor of `quant.kinetics@1`: areas CSV, samples and optional UV peaks in, the `kinetics-series/1` JSON out.
pub fn kinetics_step() -> Step {
    Step {
        ins: vec![
            Port::new("areas", DataType::Report, "Areas per file and ion as CSV: file (or sample), id (or analyte, name), area; optional state (the table of quant.targets)"),
            Port::new("samples", DataType::Samples, "Roles, times and series of the files (a samples/1 document); a t0 file stays in its series, one of no series joins them all"),
            Port { optional: true, ..Port::new("uv", DataType::Peaks, "UV peaks of the files (chrom.uv_peaks): the peak of the reference, one per file, is the injection check") },
        ],
        outs: vec![Port::new("kinetics", DataType::Report, "Normalisation factor per file, the points, the first-order fit of every ion and series with its interval, the choices and the warnings (kinetics-series/1)")
            .format("kinetics-series/1")],
        params: vec![
            Param::text("ids", "Ions to fit")
                .default_str("")
                .doc("Ids of the areas table separated by semicolons; empty = every id."),
            Param::boolean("use_t0", "Start every series at t0")
                .default_bool(true)
                .doc("A t0 file starts its own series, or every series when it has none, at its time (0 if unknown)."),
            Param::choice("missing", "A file with no peak", &["skip", "zero"])
                .default_str("skip")
                .doc("Skip leaves the point out and counts it; zero gives it an area of 0."),
            Param::choice("uv_mode", "UV reference", &["normalise", "check"])
                .default_str("normalise")
                .doc("Normalise divides each area by its file's UV factor; check only reports the factors."),
            Param::number("uv_rt", "UV reference RT")
                .min(0.0)
                .default_num(0.0)
                .unit("min")
                .doc("Apex of the UV peak that does not react; 0 takes the median apex of the largest peak."),
            Param::number("uv_rt_tol", "UV RT tolerance")
                .min(0.0)
                .default_num(DEFAULT_UV_RT_TOL)
                .unit("min")
                .doc("A file whose UV peak is farther than this from the reference RT has no reference peak."),
            Param::number("uv_tol", "UV factor tolerance")
                .min(0.0)
                .default_num(DEFAULT_UV_TOL)
                .unit("%")
                .doc("A file whose factor differs from 1 by more than this is flagged uv_off and warned; it is never dropped."),
            Param::integer("boot", "Bootstrap resamples")
                .min(10.0)
                .default_num(DEFAULT_BOOT as f64)
                .doc("Residual bootstrap of k for its 95 % interval."),
            Param::text("products", "Formation-decay ions")
                .default_str("")
                .doc("Ids fitted as formed from the parent and then decaying (k2); empty = none."),
            Param::text("parent", "Parent ion")
                .default_str("")
                .doc("Id whose first-order k is k1 of each product, in the same series."),
            Param::number("k1", "Given parent k")
                .min(0.0)
                .default_num(0.0)
                .unit("1/min")
                .doc("k1 for the products; above 0 it replaces the parent's fit."),
            Param::integer("seed", "Bootstrap seed").min(0.0).default_num(0.0).advanced(),
        ],
        runs_in: RunsIn {
            wasm: Some("flowcal"),
            native: true,
            ..RunsIn::default()
        },
        errors: vec![
            "err.flow.kinetics.areas",
            "err.flow.kinetics.uv",
            "err.flow.kinetics.row",
            "err.flow.kinetics.param",
            "err.flow.kinetics.samples",
        ],
        ..Step::core(
            "quant.kinetics",
            "First-order rate",
            "Joins the areas of fixed RT windows to the times of the series, divides them by the UV area of a reference peak per file when a UV table is wired, and fits a first-order decay per ion and series: k, its 95 % interval, half-life and R2, with the factor of every file and every choice in the output.",
        )
    }
}

/// The shares of the fits, one report of progress each.
const SHARES: usize = 100;

fn kinetics_job(r: &FileRunner, job: &Job) -> Result<Made> {
    let (areas, samples) = (read_one(r, job, "areas")?, read_one(r, job, "samples")?);
    let uv = read_all(r, job, "uv")?;
    let uv = uv.first().map_or(&[][..], |u| &u.1[..]);
    let q = prepare(&job.resolved.params, &areas.1, &samples.1, uv)?;
    // the text does not depend on the shares nor on the workers: every fit has its own random numbers
    let workers = std::thread::available_parallelism().map_or(1, |w| w.get());
    let points = q.needed();
    let shares: Vec<_> = points
        .chunks(points.len().div_ceil(SHARES).max(1))
        .collect();
    let (gate, done) = (r.gate(job), AtomicUsize::new(0));
    let fits = crate::par::par_map_with(workers, shares.len(), |k| {
        let fits = q.fit(shares[k]);
        gate.pace()(done.fetch_add(1, Ordering::Relaxed) + 1, shares.len());
        fits
    });
    let (json, warnings) = q.finish(fits.into_iter().flatten().collect())?;
    let path = r.work.join(format!("{}.json", job.instance.id));
    crate::flow_out::lock::put(&path, json)?;
    let mut made = Made::new("kinetics", r.keep(path, DataType::Report)?);
    made.warnings = warnings;
    Ok(made)
}

#[cfg(test)]
#[path = "flow_kinetics_tests.rs"]
mod tests;
