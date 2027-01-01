//! The `msn` group: graph of an MSn infusion, the library of MSn trees and the fragmentation rules.

use super::{pre, Entry};
#[path = "tree.rs"]
mod tree;

pub(crate) static TABLE: &[Entry] = &[
    Entry::new(
        "msn graph",
        "mzlab-cli msn graph FILE.mzML [--formula ION] [--precursor-tol T] [--merge-energies] [--summary] [...]   fragment graph",
        |a| crate::msn_graph::cmd(a.into_iter()),
    )
    .schema("msn-graph/1")
    .exits(&[0, 1, 2, 4, 5, 6]),
    Entry::new(
        "msn complete",
        "mzlab-cli msn complete GRAPH.json [--out PATH]   add nodes",
        |a| crate::msn_graph::cmd(pre("complete", a).into_iter()),
    )
    .exits(&[0, 1, 2, 4, 6]),
    Entry::new(
        "msn compare",
        "mzlab-cli msn compare GRAPH.json GRAPH.json [--out PATH]   compare graphs",
        |a| crate::msn_graph::cmd(pre("compare", a).into_iter()),
    )
    .exits(&[0, 1, 2, 4, 6]),
    Entry::new(
        "msn figure",
        "mzlab-cli msn figure GRAPH.json [--figure LIST] [--view tree|radial] [--out STEM]   graph figure",
        |a| crate::msn_graph::cmd(pre("figure", a).into_iter()),
    )
    .schema("msn-figures/1")
    .exits(&[0, 1, 2, 4, 6]),
    Entry::new(
        "msn lib add",
        "mzlab-cli msn lib add LIB.json FILE.mzML --id ID --formula ION [--dry-run]   add infusion",
        |a| crate::msn_lib::cmd(pre("add", a)),
    )
    .schema("msn-lib-op/1")
    .exits(&[0, 1, 2, 4, 6]),
    Entry::new(
        "msn lib build",
        "mzlab-cli msn lib build MANIFEST.tsv [--dry-run]   build",
        |a| crate::msn_lib::cmd(pre("build", a)),
    )
    .schema("msn-lib-op/1")
    .exits(&[0, 1, 2, 4, 6]),
    Entry::new(
        "msn lib export",
        "mzlab-cli msn lib export LIB.json   spectra",
        |a| crate::msn_lib::cmd(pre("export", a)),
    )
    .schema("msn-lib-export/1")
    .exits(&[0, 1, 2, 4, 6]),
    Entry::new(
        "msn lib search",
        "mzlab-cli msn lib search ...   tree search",
        |a| crate::msn_lib::cmd(pre("search", a)),
    )
    .schema("msn-search/1")
    .exits(&[0, 1, 2, 4, 6]),
    Entry::new(
        "msn rules",
        "mzlab-cli msn rules RECORD... [--rules] [--decoy SEED]   rules vs library",
        crate::msn_rules::run,
    )
    .schema("msn-rules/1")
    .exits(&[0, 1, 2, 4, 6]),
    Entry::new(
        "msn rules sum",
        "mzlab-cli msn rules sum DOC...   sum of msn-rules/1",
        |a| crate::msn_rules::run(pre("sum", a)),
    )
    .schema("msn-rules-sum/1")
    .exits(&[0, 1, 2, 4, 6]),
    Entry::new(
        "msn tree",
        "mzlab-cli msn tree FILE [--precursor-tol T] [--merge-energies] [--sample ID] [--out PATH]   precursor tree",
        tree::run,
    )
    .schema("msn-tree/1")
    .exits(&[0, 1, 2, 4, 5, 6]),
];
