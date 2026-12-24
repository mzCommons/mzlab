//! `quant.semi_estimate`: the step descriptor of the semi-quantitative estimate (`mzlab_feat::flow_semi`).

use mzlab_core::step::{DataType, Param, Port, RunsIn, Step};

use super::FEAT_CEILING;

/// `quant.semi_estimate`: a semi-quantitative concentration with an interval per feature, from the user's own standards (`flow_semi`), exported with the steps of `mzlab-cli`.
pub(super) fn quant_semi_estimate() -> Step {
    Step {
        ins: vec![
            Port::new("table", DataType::Table, "Aligned feature table (.mzfeat)"),
            Port::new("standards", DataType::Report, "Your standards: CSV with the columns id (row of the table) and conc (concentration)").format("csv:semi_standards"),
        ],
        outs: vec![
            Port::new("estimates", DataType::Report, "One row per feature: estimate, interval, factor, model, domain, unit (CSV)").format("csv:semi_estimate"),
            Port::new("model", DataType::Report, "The model: standards, line, spread, retention range, leave-one-out check (semiquant/1)").format("semiquant/1"),
        ],
        params: vec![Param::text("unit", "Unit label")
            .default_str("ng/mL")
            .doc("Label written in every row: 1 to 16 characters, no comma, quote or line break.")],
        runs_in: RunsIn {
            wasm: Some("flowtab"),
            wasm_ceiling_bytes: Some(FEAT_CEILING),
            native: true,
        },
        errors: vec!["err.flow.semi.standards", "err.flow.semi.params", "err.flow.semi.table"],
        ..Step::core(
            "quant.semi_estimate",
            "Semi-quantitative estimate",
            "Estimates the concentration of every feature from the standards you measured: the response factor (area / concentration) of each standard is modelled in log space against the retention time (a line from 5 standards, the median below) and a feature gets area / factor with a 90 % interval. The estimate sits in its own columns; the standards rows get none. Nothing from other people's data is inside the model.",
        )
    }
}
