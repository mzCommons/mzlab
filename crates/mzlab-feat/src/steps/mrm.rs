//! The `step/1` descriptor of `features.mrm@1` (`mrm/step.rs`): the feature table of a series of MRM files, from the transitions the files hold. In
//! `flowtab` in the browser and native in `flow run`; exported with the steps of `mzlab-cli` (`docs/schemi/steps-cli-1.json`).

use super::FEAT_CEILING;
use crate::mrm::MrmParams;
use mzlab_core::step::{DataType, Param, Port, RunsIn, Step};

fn params(d: &MrmParams) -> Vec<Param> {
    vec![
        Param::number("snr", "Min. S/N")
            .min(0.0)
            .default_num(d.snr)
            .doc("A peak rises this many standard deviations of the noise over the higher of its valleys, on the averaged chromatogram")
            .tip("How far a peak must rise over the noise."),
        Param::number("min_height", "Min. height")
            .min(0.0)
            .default_num(d.min_height)
            .unit("counts")
            .doc("A peak lower than this on the averaged chromatogram is not kept")
            .tip("Lowest peak kept; in a file with values under 1 the default is ten times its smallest value."),
        Param::number("min_width", "Min. peak width")
            .min(0.0)
            .default_num(d.min_width_s)
            .unit("s")
            .doc("Shortest peak at its base: the chromatogram is averaged over half of it and a peak spans at least all of it")
            .tip("Shortest peak at its base; it also sets the averaging of the chromatogram."),
        Param::number("rt_gap", "RT gap")
            .min(0.0)
            .default_num(d.rt_gap)
            .unit("min")
            .doc("Peaks of one transition in different files closer than this are one row"),
        Param::boolean("fill", "Fill cells")
            .default_bool(d.fill)
            .doc("Integrates the chromatogram where a file has the transition and no peak: the cell is filled, or not acquired when the file did not cover that RT; off: these cells are absent")
            .tip("Integrates a file that has the transition but no peak at the RT of the row."),
        Param::number("fill_tol", "Fill RT margin")
            .min(0.0)
            .default_num(d.fill_tol)
            .unit("min")
            .doc("Added on both sides of the peak window when a cell is filled")
            .advanced(),
    ]
}

/// `features.mrm`: the peaks of every transition of the files, aligned by transition and RT.
pub fn mrm() -> Step {
    Step {
        ins: vec![Port::new("source", DataType::Mzml, "mzML files with SRM chromatograms (Q1 > Q3)").many()],
        outs: vec![Port::new("table", DataType::Table, "Feature table, one row per transition and peak")],
        params: params(&MrmParams::default()),
        runs_in: RunsIn {
            wasm: Some("flowtab"),
            wasm_ceiling_bytes: Some(FEAT_CEILING),
            native: true,
        },
        errors: vec!["err.flow.mrm.noTransitions", "err.transitions.manifest"],
        ..Step::core(
            "features.mrm",
            "MRM feature table",
            "Finds the peaks of every SRM transition the files hold, with no transition list, and aligns them by Q1, Q3 and RT into one feature table. A transition a file does not have is an absent cell. SIM channels, which have no Q3, are left out.",
        )
    }
}
