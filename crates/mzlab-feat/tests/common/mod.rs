//! Shared by the loss-report tests: a graph and its tree of one MS2 and one MS3 step, formulas given.

pub fn gas_path_fixture(
    a: &str,
    b: &str,
    c: &str,
) -> (mzlab_core::msngraph::Graph, mzlab_core::msntree_build::Tree) {
    use mzlab_core::elements::{mass, parse_formula, ELECTRON};
    use mzlab_core::msngraph::{build, Input, Options, Spettro};
    use mzlab_core::msntree_build::{tree_of, Grouping};
    let ion = |f: &str| mass(&parse_formula(f).unwrap()) - ELECTRON;
    let path = [
        (ion(a), "HCD".to_owned(), 25.0),
        (ion(b), "CID".to_owned(), 30.0),
    ];
    let tree = tree_of(
        [(1, None), (2, Some(&path[..1])), (3, Some(&path[..]))],
        &Grouping::default(),
    );
    let peak = |f| Spettro {
        mz: vec![ion(f)],
        rel: vec![100.0],
    };
    let graph = build(
        &Input {
            tree: &tree,
            ms1: Some(&peak(a)),
            spettri: &[peak(b), peak(c)],
            widths: &[],
            polarita: 1,
        },
        &Options {
            formula: Some("C3H7NO+H".into()),
            ..Options::default()
        },
    );
    (graph, tree)
}
