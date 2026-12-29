//! The descriptor of `tp.chains@1` (`tp_chains`): the labelled table and the series of a products search from a polymer. It runs natively and in the `.wasm` `flowtab`.

use mzlab_core::step::{DataType, Facets, Param, Port, Step};

/// `tp.chains`: one row per product of the chains with n, end groups, loss, reaction and area per file.
pub(super) fn chains() -> Step {
    let any = Facets {
        resolution: vec!["hr"],
        ..Facets::default()
    };
    Step {
        ins: vec![
            Port::new("hypotheses", DataType::Transform, "Chains and products of a polymer (tp.generate)").requires(any),
            Port::new("union", DataType::Report, "The targets and the rows they came from (features.union, union/1)").format("union/1"),
            Port::new("areas", DataType::Report, "Areas of the targets in each file (quant.targets, CSV)"),
        ],
        outs: vec![
            Port::new("table", DataType::Report, "One line per product: n, end groups, loss, reaction, m/z, RT, state and area per file, series (CSV)"),
            Port::new("chains", DataType::Report, "The same rows with the series and the limits used (JSON)").format("tp-chains/1"),
        ],
        params: vec![
            Param::number("min_sn", "Min. S/N").min(0.0).max(1000000.0).default_num(crate::tp_chains::MIN_SN)
                .doc("A detected peak under this signal to noise is listed as weak, not as a hit")
                .tip("A detected peak under this S/N is listed as weak."),
            Param::integer("min_points", "Min. points").min(1.0).max(1000.0).default_num(crate::tp_chains::MIN_POINTS).unit("scans")
                .doc("A detected peak with fewer points than this is listed as weak, not as a hit")
                .tip("A peak with fewer points than this is listed as weak."),
        ],
        runs_in: super::stats::flowtab(),
        errors: vec!["err.tp.chains"],
        ..Step::core(
            "tp.chains",
            "Polymer products table",
            "Lists the products of a polymer search with their chain length, end groups, lost molecule and reaction, the area in each file and whether it is a real signal, and the series whose retention time follows the chain length.",
        )
    }
}
