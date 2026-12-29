//! The error rate of the groups by competition of each one with its own decoy (picked groups: Savitski et al. 2015, 10.1074/mcp.M114.046995; The et al. 2022,
//! 10.1016/j.mcpro.2022.100437). Without it a long list of spectra gives most proteins a decoy hit too, and the rate comes out far too high.

use std::collections::BTreeSet;

use mzlab_picchi::sortc;

use super::groups::Group;
use crate::pepsearch::q_values;

/// From the best score, a group is out when the other kind of one of its members has already come; at the same score the decoy comes first.
pub(super) fn pick(groups: &mut [Group]) {
    let mut order: Vec<usize> = (0..groups.len()).collect();
    sortc::slice_by(&mut order, |a, b| {
        let (g, h) = (&groups[*a], &groups[*b]);
        let by = h.score.total_cmp(&g.score);
        by.then(h.decoy.cmp(&g.decoy)).then(a.cmp(b))
    });
    let mut seen: BTreeSet<(u32, bool)> = BTreeSet::new();
    order.retain(|k| {
        let g = &groups[*k];
        let first = !g.members.iter().any(|m| seen.contains(&(*m, !g.decoy)));
        if first {
            seen.extend(g.members.iter().map(|m| (*m, g.decoy)));
        }
        first
    });
    let pairs: Vec<(f64, bool)> = (order.iter())
        .map(|k| (groups[*k].score, groups[*k].decoy))
        .collect();
    for (k, q) in order.into_iter().zip(q_values(&pairs)) {
        groups[k].q = Some(q);
    }
}
