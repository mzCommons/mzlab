//! Shared: a design of two conditions compared with the first.

use mzlab_core::design::{self, Condition, Design, DesignComparison};

pub fn design_json() -> Vec<u8> {
    let c = |n: &str| Condition {
        name: n.into(),
        replicates: 3,
        levels: Vec::new(),
    };
    design::to_json(&Design {
        conditions: vec![c("A"), c("B")],
        reference: Some("A".into()),
        comparisons: vec![DesignComparison::VsReference],
        factors: Vec::new(),
        batches: Vec::new(),
    })
    .into_bytes()
}
