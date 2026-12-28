//! The descriptor of `tp.scheme@1` (`flow_scheme`): the transformation scheme of a run as a table of arcs and a figure. It runs natively and in the `.wasm` `flowtab`.

use mzlab_core::step::{DataType, Facets, Param, Port, Step};

/// `tp.scheme`: columns by reactions from the parent, one box per product, arrows with the reaction, dashed where only the network has the arc.
pub(super) fn scheme() -> Step {
    let any = Facets {
        resolution: vec!["hr", "lr"],
        ..Facets::default()
    };
    Step {
        ins: vec![
            Port::new("tp", DataType::Tp, "Rows linked to the parent by tp.link (tp/2 and interp/1)").requires(any),
            Port { optional: true, ..Port::new("network", DataType::Transform, "Arcs between the products (rete/1 of tp.network)") },
            Port { optional: true, ..Port::new("levels", DataType::Annot, "Identification levels by row id (annot/1), written in the boxes") },
            Port { optional: true, ..Port::new("parent", DataType::Structure, "The parent file: with its structure the arcs from the parent name only the reactions its functional groups allow") },
        ],
        outs: vec![
            Port::new("arcs", DataType::Report, "One line per arc: reaction, change of formula and mass, source, generation, evidence (CSV)").format("tp-scheme/1"),
            Port::new("figure", DataType::Report, "The scheme (SVG)"),
            Port::new("evidence", DataType::Report, "Observed differences and structural hypotheses by product in this group (JSON)").format("tp-evidence/1"),
        ],
        params: vec![
            Param::choice("arcs", "Arcs drawn", &["main", "all"]).default_str("main").doc("main: the best supported arrow into each product; all: the others too, thin and with no words"),
        ],
        runs_in: super::stats::flowtab(),
        errors: vec!["error.tpNoBlock", "error.rete.noInterp", "err.compare.input", "err.compare.param"],
        ..Step::core(
            "tp.scheme",
            "Transformation scheme",
            "Draws how the products come from the parent: columns by the number of reactions, a box per product with its formula, m/z, RT and level, and an arrow with the reaction and the change of formula, dashed where only the network links the two. Products no reaction explains stay in a box of their own. The same arcs are written as a table with their mass, source, generation and evidence.",
        )
    }
}
