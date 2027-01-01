//! `quant.targets@1`: a table of (m/z, RT window) targets integrated in the scan index of every file, one pass per file
//! (`mzlab_feat::quant_targets::Job`, as `mzlab-cli quant targets` runs it, files on a pool of threads), the long table as CSV and the log of every choice as JSON.
//! Called by `flow.rs`; in the browser the same engine runs in the `.wasm` `flowtab` (`flow-web-quanttargets.js`, parity: `tests/test_quant_targets_wasm.py`).

use std::sync::atomic::{AtomicUsize, Ordering};

use mzlab_core::error::{Error, Result};
use mzlab_core::flow::Job;
use mzlab_core::json::Value;
use mzlab_core::step::{DataType, Param, Port, RunsIn, Step};

use crate::flow::{all_inputs, read_one, Exec, FileRunner, Made};

pub(crate) const EXECUTORS: &[(&str, Exec)] = &[("quant.targets", Exec::Made(targets_job))];

/// The ion-scale parameters (opt-in `ions`, the scan type and the method values), placed after `rt_span`.
fn with_ion_params(mut params: Vec<Param>) -> Vec<Param> {
    let at = params
        .iter()
        .position(|p| p.name == "rt_span")
        .map_or(params.len(), |i| i + 1);
    let ion = vec![
        Param::boolean("ions", "Ion scale").default_bool(false)
            .doc("Also write area, height and S/N in ions (area_ions, height_ions, sn_ions) with the factor of each file and polarity (ions_per_cps, ion_source, ion_scan_type); the cps columns do not change. The factor is the time of a point from the method values below, else 1 / the ion quantum of the file; the log says which, per file")
            .tip("Add the ion-scale columns: area, height and Poisson S/N in ions, with each file's factor."),
        Param::choice("scan_type", "Scan type (ions)", &["auto", "ems", "epi", "q1", "sim", "other"]).default_str("auto")
            .doc("The scan type that sets the time of a point (ions on): auto reads it from the scans of each file")
            .tip("Scan type that sets the time of a point; auto reads it from the scans of each file.")
            .advanced(),
        Param::number("fill_ms", "Fill time (ions)").min(0.0).default_num(0.0).unit("ms").advanced()
            .doc("Fill time of an ems or epi scan (ions on); it never changes the ions, they follow the step time")
            .tip("Fill time of an ems or epi scan; it never changes the ions, they follow the step time."),
        Param::number("dwell_ms", "Dwell time (ions)").min(0.0).default_num(0.0).unit("ms").advanced()
            .doc("Dwell time of a sim scan (ions on); 0 = not given"),
        Param::number("scan_s", "Q1 scan time (ions)").min(0.0).default_num(0.0).unit("s").advanced()
            .doc("Scan time of a q1, ems or epi scan (ions on), with step_da, mass_lo and mass_hi; 0 = not given"),
        Param::number("step_da", "Q1 step (ions)").min(0.0).default_num(0.0).unit("Da").advanced()
            .doc("Step of a q1, ems or epi scan (ions on); 0 = not given"),
        Param::number("mass_lo", "Q1 range start (ions)").min(0.0).default_num(0.0).unit("Da").advanced()
            .doc("Lowest mass of a q1, ems or epi scan (ions on); 0 = not given"),
        Param::number("mass_hi", "Q1 range end (ions)").min(0.0).default_num(0.0).unit("Da").advanced()
            .doc("Highest mass of a q1, ems or epi scan (ions on); 0 = not given"),
    ];
    params.splice(at..at, ion);
    params
}

/// The descriptor of `quant.targets@1`.
pub fn quant_targets_step() -> Step {
    Step {
        ins: vec![
            Port::new("raw", DataType::Mzidx, "Scan index of each file (.mzidx)").many(),
            Port::new("targets", DataType::Report, "Targets as CSV or JSON: id, mz, rt_min, rt_max, optional polarity (+ or -), role (target, standard, parent, or quantifier and qualifier: the ions of one compound) and compound")
                .formats(&["csv", "json"]),
        ],
        outs: vec![
            Port::new("table", DataType::Report, "One row per file and target: area, height, S/N, apex RT, flag, state (detected, forced, absent, or na where the file has no scan) and the evidence of the peak (CSV)").format("csv"),
            Port::new("log", DataType::Report, "Parameters, the m/z offset of every file with its evidence, automatic choices and warnings (quant-targets-log/1)")
                .format("quant-targets-log/1"),
        ],
        params: with_ion_params(vec![
            Param::number("da", "XIC half window").min(0.001).max(5.0).unit("Da").doc("Every trace sums the signal within this of the target m/z (after the offset)").tip("Leave empty for automatic windows per file and scan level, using measured peak widths for high-resolution profiles."),
            Param::number("min_sn", "Min. S/N").min(0.0).default_num(3.0)
                .doc("A peak under this is reported with its numbers and flagged below_threshold; it does not count as detected"),
            Param::integer("min_points", "Min. points per peak").min(1.0).default_num(5.0)
                .doc("A peak with fewer points between its edges is flagged bad_shape"),
            Param::number("min_shape", "Min. Gaussian shape").min(0.0).max(1.0).default_num(0.5)
                .doc("A peak whose correlation with a Gaussian of the same apex and width is under this is flagged bad_shape"),
            Param::integer("min_half", "Min. scans over half height").min(0.0).default_num(0.0)
                .doc("A peak with fewer scans in an unbroken run at or over half its height is flagged bad_shape; 0 = off. Noise blips are one or two scans wide")
                .tip("Shape gate: needs this many scans over half the peak height (0 = off)."),
            Param::number("max_fwhm", "Max. width (FWHM)").min(0.0).default_num(0.0).unit("s")
                .doc("A peak wider than this at half height is flagged bad_shape; 0 = off")
                .advanced(),
            Param::number("max_asym", "Max. asymmetry").min(0.0).default_num(0.0)
                .doc("A peak whose right/left (or left/right) width at 10 % of the height is over this is flagged bad_shape; 1 or more, 0 = off")
                .tip("Shape gate: widest left/right ratio at 10 % height (1 or more, 0 = off).")
                .advanced(),
            Param::text("offset", "m/z offset").default_str("0")
                .doc("Observed minus true m/z: 0, a number of Da (|D| <= 0.6), auto (measured in each file and polarity on the first standard or parent row; none: 0, logged) or auto:MZ[@RT]")
                .tip("Observed minus true m/z: 0, a number of Da, or auto to measure it on a standard."),
            Param::text("rt_ref", "RT reference").default_str("off")
                .doc("Follow an internal reference between batches: off, auto (first standard or parent row) or a target id, each with an optional @RT where it is expected (else its window centre); every window moves by the apex found minus that, per file; the log and the rt_shift_min column say what was done")
                .tip("Keep the RT windows on an internal reference when batches drift."),
            Param::number("rt_span", "RT search half-width").min(0.05).max(5.0).default_num(0.6).unit("min").advanced()
                .doc("The reference apex is looked for in its window widened by this on each side (rt_ref on)"),
            Param::text("blank_pattern", "Blank files").default_str("")
                .doc("Comma list of case-insensitive globs over the file names; a target detected in a blank flags the samples in_blank"),
            Param::boolean("replicates", "Replicate rule").default_bool(false)
                .doc("Read every peak of each trace, not the tallest: a target is kept for a group of files only when each file of the group has a peak (S/N 5, 5 points, local noise) at the same time, within 0.15 min, and no blank has one there. The table gains rep_* columns (group, apex, S/N, points, height, files, blanks) and the log lists each kept peak with its numbers per file. Needs blank_pattern; off writes no new column or key")
                .tip("Keep a target only if every file of a group has its peak and no blank does."),
            Param::text("replicate_groups", "Replicate groups").default_str("")
                .doc("Groups apart by ';', each a comma list of case-insensitive globs over the file names (replicates on); empty = every file that is no blank is one group")
                .tip("Groups of replicate files for the rule, apart by semicolons; empty means one group.")
                .advanced(),
            Param::text("standards", "Standard files").default_str("")
                .doc("Comma list of case-insensitive globs over the file names; with quantifier and qualifier rows in the targets, the median ion ratio of these files is the reference of the ion_ratio columns")
                .tip("Files whose ion ratios are the reference for the quantifier and qualifier rows."),
            Param::integer("ms_level", "MS level").min(1.0).max(10.0).default_num(1.0).advanced(),
            Param::integer("smooth_half", "Smoothing half window").min(0.0).max(30.0).default_num(0.0).unit("points")
                .doc("Savitzky-Golay half window of the detection copy (peak auto-lr); 0 = automatic per trace, written in the smooth_half column")
                .advanced(),
            Param::number("valley", "Valley depth").min(0.0).max(100.0).default_num(10.0).unit("%")
                .doc("Two peaks are split when the valley between them is under this % of the lower apex (peak auto-lr)")
                .advanced(),
        ]),
        runs_in: RunsIn {
            native: true,
            wasm: Some("flowtab"),
            ..RunsIn::default()
        },
        errors: vec![
            "err.quant.targets.table",
            "err.quant.targets.empty",
            "err.quant.targets.param",
            "err.quant.targets.needsIons",
            "err.quant.targets.noFiles",
        ],
        ..Step::core(
            "quant.targets",
            "Target list",
            "Integrates every (m/z, RT window) target of a table in every file with the peak engine of peak auto-lr, one pass over each file: area, height, S/N, apex RT, flags (no_peak, below_threshold, bad_shape, edge, saturated, in_blank, no_scans) and a state (detected, forced, absent). Every row is written; a peak under the thresholds keeps its numbers and its flag.",
        )
    }
}

fn targets_job(r: &FileRunner, job: &Job) -> Result<Made> {
    let raw = job
        .inputs
        .iter()
        .find(|(n, _)| n == "raw")
        .map(|(_, v)| v.as_slice())
        .unwrap_or_default();
    let paths = all_inputs(r, job, "raw");
    let names: Vec<String> = raw.iter().map(|a| r.source_name(a)).collect();
    let targets = read_one(r, job, "targets")?.1;
    let params: Vec<(String, Value)> = job.resolved.params.clone();
    // one pass per file on the pool (at most MAX_WORKERS at once, each with its share of the memory budget), joined in file order: the
    // bytes of one worker and of many are the same
    let workers = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .clamp(1, mzlab_feat::quant_targets::MAX_WORKERS);
    let q = mzlab_feat::quant_targets::prepare(&names, &targets, &params)?.with_workers(workers);
    let (gate, done) = (r.gate(job), AtomicUsize::new(0));
    let passes = crate::par::par_map_with(workers, q.files(), |k| match paths.get(k) {
        Some(path) => {
            let pass = q.file(k, crate::flow_base::open(path)?);
            gate.pace()(done.fetch_add(1, Ordering::Relaxed) + 1, q.files());
            pass
        }
        None => Err(Error::new("err.flow.port.missing").with("port", "raw")),
    });
    let out = q.finish(passes.into_iter().collect::<Result<Vec<_>>>()?);
    let csv = r.work.join(format!("{}.csv", job.instance.id));
    crate::flow_out::lock::put(&csv, &out.csv)?;
    let log = r.work.join(format!("{}.log.json", job.instance.id));
    crate::flow_out::lock::put(&log, &out.log)?;
    let mut made = Made::new("table", r.keep(csv, DataType::Report)?);
    made.extra = Some(("log", r.keep(log, DataType::Report)?));
    made.warnings = out.warnings;
    Ok(made)
}
