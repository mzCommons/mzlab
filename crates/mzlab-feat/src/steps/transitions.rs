//! The `step/1` descriptor of `chrom.transitions@3` (`transitions/`): the integration of the SIM ions and SRM transitions of a table in triple quadrupole
//! mzML files. In `flowtab` in the browser and native in `flow run`; exported with the steps of `mzlab-cli` (`docs/schemi/steps-cli-1.json`).

use super::FEAT_CEILING;
use mzlab_core::json::Value;
use mzlab_core::step::{DataType, Facets, Param, Port, Preset, RunsIn, Step};

/// The example table shipped with the program (`data/transitions-example-1.csv`): rows written as formula + adduct, no RT.
pub const EXAMPLE_1: &str = include_str!("../../data/transitions-example-1.csv");

fn example_1() -> Preset {
    Preset {
        id: "example_1",
        title: "Example table 1 (products, [M+H]+)",
        when: Facets::default(),
        params: vec![("transitions", Value::Str(EXAMPLE_1.to_string()))],
        evidence: "data/transitions-example-1.csv",
        algorithm: None,
    }
}

/// The optional shape gates (`transitions/gates.rs`), all off by default so the outputs keep their bytes.
fn gate_params() -> Vec<Param> {
    vec![
        Param::integer("min_half", "Min. scans over half height")
            .min(0.0)
            .default_num(0.0)
            .doc("A peak with fewer scans in an unbroken run at or over half its height is flagged bad_shape (state forced, numbers kept); 0 = off. Noise blips are one or two scans wide (peaks and table outputs)")
            .tip("Shape gate: needs this many scans over half the peak height (0 = off).")
            .advanced(),
        Param::number("max_fwhm", "Max. width (FWHM)")
            .min(0.0)
            .default_num(0.0)
            .unit("s")
            .doc("A peak wider than this at half height is flagged bad_shape; 0 = off")
            .advanced(),
        Param::number("max_asym", "Max. asymmetry")
            .min(0.0)
            .default_num(0.0)
            .doc("A peak whose right/left (or left/right) width at 10 % of the height is over this is flagged bad_shape; 1 or more, 0 = off")
            .tip("Shape gate: widest left/right ratio at 10 % height (1 or more, 0 = off).")
            .advanced(),
    ]
}

/// `chrom.transitions`: the table of SIM ions / SRM transitions integrated in each file, or the candidate peaks of the rows without an RT.
pub fn transitions() -> Step {
    Step {
        ins: vec![Port::new("source", DataType::Mzml, "mzML files of a triple quadrupole (SIM or SRM chromatograms)").many()],
        outs: vec![Port::new("peaks", DataType::Report, "Areas, heights and apex RT of each row in each file, or candidate peaks (CSV)")],
        params: [vec![
            Param {
                list: Some("transitions"),
                ..Param::text("transitions", "Transition table")
            }
            .doc("CSV with the header name;q1;q3;polarity;rt;rt_window;isomer_group;note;formula;adduct: q3 empty for a SIM ion, q1 empty to take it from formula and adduct ([M+H]+ or [M-H]- by polarity), rt empty when not known yet")
            .label("Transition table")
            .tip("One row per SIM ion or SRM transition; leave RT empty to look for candidates."),
            Param::choice("output", "Output", &["peaks", "table", "candidates"])
                .default_str("peaks")
                .doc("peaks: one row per file and table row; table: one row per table row with the area and apex RT of each file; candidates: the peaks of the rows without an RT")
                .tip("Long list, one row per transition, or candidate peaks."),
            Param::number("mz_tol", "m/z tolerance")
                .min(0.0)
                .default_num(0.5)
                .unit("Da")
                .doc("A chromatogram belongs to a row when its Q1 (and Q3) are within this of the row's"),
            Param::number("rt_window", "RT half window")
                .min(0.0)
                .default_num(0.3)
                .unit("min")
                .doc("The peak is searched in RT plus and minus this when the row writes no window"),
            Param::choice("baseline", "Baseline", &["edges", "zero"])
                .default_str("edges")
                .doc("zero: the whole area under the trace down to zero between the edges of the peak (signed), so any background under the peak is part of it; edges: the area above the straight line between the same edges (what a version 1 plan keeps); a baseline column says which")
                .tip("The line between the edges, or down to zero."),
            Param::number("snr_min", "Min. S/N")
                .min(0.0)
                .default_num(3.0)
                .doc("A peak under this signal-to-noise is reported as no_peak"),
            Param::choice_num("smooth", "Smoothing", &[1.0, 3.0, 5.0])
                .default_num(3.0)
                .unit("points")
                .doc("1 = none, 3 = 1-2-1, 5 = 1-4-6-4-1 before the apex and the edges are found")
                .advanced(),
            Param::choice("snr_basis", "S/N noise", &["raw", "smoothed"])
                .default_str("raw")
                .doc("raw: the noise of the S/N is read on the raw trace far from the peak; smoothed: on the smoothed trace, the former reading, 1.6-1.8 times too high at smoothing 3")
                .tip("Read the noise on the raw trace, or on the smoothed one.")
                .advanced(),
            Param::integer("min_points", "Min. points per peak")
                .min(1.0)
                .default_num(3.0)
                .doc("A peak with fewer points above 5 % of its height is reported as no_peak")
                .advanced(),
            Param::integer("max_candidates", "Candidates per trace")
                .min(1.0)
                .default_num(5.0)
                .doc("Most candidate peaks taken from the trace of each file (candidates output)"),
            Param::number("group_rt", "RT gap of a group")
                .min(0.0)
                .default_num(0.1)
                .unit("min")
                .doc("Candidate apexes of different files closer than this are one candidate (candidates output)"),
        ], gate_params()]
        .concat(),
        presets: vec![example_1()],
        runs_in: RunsIn {
            wasm: Some("flowtab"),
            wasm_ceiling_bytes: Some(FEAT_CEILING),
            native: true,
        },
        errors: vec!["err.transitions.table", "err.transitions.empty", "err.transitions.noChannel", "err.transitions.manifest", "err.transitions.param"],
        version: 3,
        ..Step::core(
            "chrom.transitions",
            "Transition table",
            "Matches each row of a table of SIM ions or SRM transitions to the chromatograms of each file at unit resolution and integrates the peak inside its RT window: area, height, apex RT, S/N and a flag when there is no peak. For rows without an RT it lists candidate peaks sorted by area; it never says which isomer a peak is.",
        )
    }
}
