//! The descriptor of `tp.pillars@1` (`flow_pillars`): the three pillars of the link of each interpreted row to its parent, side by side. It runs natively and
//! in the `.wasm` `flowpillars` (a module of its own); the defaults are the constants of `flow_pillars` and of `table.kinetic_class`.

use crate::flow_pillars::{COS_MIN, RT_MARGIN, SHARED_MIN};
use mzlab_core::statref::{RefOpts, FLOOR};
use mzlab_core::step::{DataType, Facets, Param, Port, Step};

/// `tp.pillars`: MS2 against the parent, side of the RT shift against the rule, rise against the parent's decay; each supports, against or no_data with its numbers.
pub(super) fn pillars() -> Step {
    let d = RefOpts::default();
    let any = Facets {
        resolution: vec!["hr", "lr"],
        ..Facets::default()
    };
    let params = vec![
        Param::number("cos_min", "Lowest MS2 cosine").min(0.0).max(1.0).default_num(COS_MIN).doc("The MS2 pillar supports the link when the modified cosine with the parent reaches this"),
        Param::number("shared_min", "Fewest shared peaks").min(0.0).default_num(SHARED_MIN).doc("Or when the row shares this many peaks with the parent: equal, shifted by the change, or a common loss"),
        Param::number("rt_margin", "RT margin").min(0.0).default_num(RT_MARGIN).unit("min").doc("A shift from the parent RT within this margin gives no side, so the RT pillar has no data"),
        Param::text("condition", "Condition").doc("The series of the samples file read by the kinetic pillar; empty takes the first one injected"),
        Param::number("factor", "Factor").min(0.0).default_num(d.factor).advanced().doc("Ratio a row must reach against T0, the blank and the dark control (table.kinetic_class)"),
        Param::number("pseudocount", "Pseudocount").min(0.0).advanced().doc("Added to both sides of every ratio; default 3 x the median of the positive blank values"),
        Param::number("floor", "Pseudocount floor").min(0.0).default_num(FLOOR).advanced().doc("Smallest estimated pseudocount"),
        Param::number("drop", "Fall of a bell").min(0.0).max(1.0).default_num(d.drop).advanced().doc("A course that peaks inside the series and ends at or below this fraction of its peak is a bell"),
    ];
    Step {
        ins: vec![
            Port::new("tp", DataType::Tp, "Rows linked to the parent by tp.link (tp/2 and interp/1)").requires(any),
            Port { optional: true, ..Port::new("samples", DataType::Samples, "Roles, times and series of the files, for the kinetic pillar") },
        ],
        outs: vec![Port::new("report", DataType::Report, "Three pillars per row, each supports, against or no_data with its numbers (pillars/1)").format("pillars/1")],
        params,
        runs_in: super::stats::flowpillars(),
        errors: vec!["error.tpNoBlock", "error.rete.noInterp", "err.compare.param", "err.compare.duplicate"],
        ..Step::core(
            "tp.pillars",
            "Pillars of the link",
            "For every row that tp.link interpreted, three pieces of evidence of its link to the parent side by side: the MS2 against the parent's (cosine, shared peaks, neutral losses), the side of the parent its RT falls on against the rule that explains it, and whether it rises while the parent decays (tmax against the parent t1/2). Each is supports, against or no_data with its numbers; nothing is combined into a score and every row is kept.",
        )
    }
}
