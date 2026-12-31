//! `quant.competition@1`: rate constants from a competition experiment. The text is `mzlab_ops::run::table::competition::competition_text`, shared
//! with the browser (`flowcal`); this file reads and writes the files. Called by `flow.rs`.

use mzlab_core::error::Result;
use mzlab_core::flow::Job;
use mzlab_core::step::{DataType, Param, Port, RunsIn, Step};
use mzlab_ops::run::table::competition::{competition_text, CONCENTRATION, MAXIMUM, TIME};

use crate::flow::{read_all, read_one, Exec, FileRunner, Made};

pub(crate) const EXECUTORS: &[(&str, Exec)] = &[("quant.competition", Exec::Made(competition_job))];

/// The descriptor of `quant.competition@1`: the runs table (and optionally an areas table) in, the `competition/1` JSON out.
pub fn competition_step() -> Step {
    Step {
        ins: vec![
            Port::new("runs", DataType::Report, "The points of the runs as CSV: run, matrix (blank or sample), concentration of the probe at the start, time, area; with areas wired, file instead of area"),
            Port { optional: true, ..Port::new("areas", DataType::Report, "Areas per file and ion as CSV: file (or sample), id (or analyte, name), area (the table of quant.targets)") },
        ],
        outs: vec![Port::new("competition", DataType::Report, "The initial rate of every run, the saturation fit of each matrix (K, or the slope when K is not determined), the scavenging rates and their difference, with equations and units (competition/1)")
            .format("competition/1")],
        params: vec![
            Param::choice("maximum", "Maximum rate of blank and sample", &MAXIMUM)
                .default_str(MAXIMUM[0])
                .doc("shared fits one Rmax for both matrices in their difference; separate fits one each."),
            Param::choice("conc_unit", "Concentration unit", &CONCENTRATION.map(|c| c.0))
                .default_str("uM")
                .doc("Unit of the concentration column."),
            Param::choice("time_unit", "Time unit", &TIME)
                .default_str("min")
                .doc("Unit of the time column."),
            Param::number("probe_k", "Rate constant of the probe")
                .min(0.0)
                .default_num(0.0)
                .unit("1/(M s)")
                .doc("Known second-order constant of the probe with the reactive species; 0 gives K without scavenging rates."),
            Param::text("probe_source", "Source of the constant")
                .default_str("")
                .doc("Reference of probe_k, copied into the report; required when probe_k is above 0."),
            Param::text("ion", "Probe ion")
                .default_str("")
                .doc("Id of the probe in the areas table; empty when the table has one id."),
            Param::integer("seed", "Bootstrap seed").min(0.0).default_num(0.0).advanced(),
        ],
        runs_in: RunsIn {
            wasm: Some("flowcal"),
            native: true,
            ..RunsIn::default()
        },
        errors: vec![
            "err.flow.competition.runs",
            "err.flow.competition.param",
            "err.flow.competition.source",
            "err.flow.kinetics.areas",
            "err.flow.kinetics.row",
        ],
        ..Step::core(
            "quant.competition",
            "Competition kinetics",
            "Rate constants from a competition experiment with a probe: the initial rate of each run from its times and areas, a saturation fit of the rate against the probe concentration for blank and sample, and from a known constant of the probe the scavenging rate of each and their difference with its 95 % interval.",
        )
    }
}

fn competition_job(r: &FileRunner, job: &Job) -> Result<Made> {
    let runs = read_one(r, job, "runs")?;
    let areas = read_all(r, job, "areas")?;
    let areas = areas.first().map_or(&[][..], |a| &a.1[..]);
    let (json, warnings) = competition_text(&job.resolved.params, &runs.1, areas)?;
    let path = r.work.join(format!("{}.json", job.instance.id));
    crate::flow_out::lock::put(&path, json)?;
    let mut made = Made::new("competition", r.keep(path, DataType::Report)?);
    made.warnings = warnings;
    Ok(made)
}
