//! Validate resolved ion assignments against the acquisition before looking up rules.
use super::{report, Mol, Observation};
use mzlab_core::adduct_table::composition;
use mzlab_core::elements::parse_formula;
use mzlab_core::msngraph::{Activation, DirectFragment, Edge, Graph};
use mzlab_core::msntree_build::{Node, Tree};

/// A graph edge in one specific tree node. Supply independently resolved ion
/// compositions in graph notation, charge and activation from the acquisition.
/// Never populate this from a transformation, a nominal loss or a pooled peak.
pub struct Acquired<'a> {
    pub edge: usize,
    pub spectrum: usize,
    pub ion: DirectFragment<'a>,
}

fn measured<'a>(
    g: &'a Graph,
    tree: &'a Tree,
    a: &Acquired<'_>,
    level: u8,
) -> Option<(&'a Edge, &'a Node)> {
    let edge = g.edges.get(a.edge)?;
    let scan = tree.nodes.get(a.spectrum)?;
    let ion = &a.ion;
    let (1, added, _, charge) = composition(ion.adduct)? else {
        return None;
    };
    if level == 2 && !added.is_empty() {
        let root = parse_formula(ion.precursor).ok()?;
        for (element, count) in parse_formula(added).ok()? {
            if !root.iter().any(|(e, n)| *e == element && *n >= count) {
                return None;
            }
        }
    }
    let (_, activation, energy) = scan.key.last()?;
    let mode = match activation.to_ascii_lowercase().as_str() {
        "cid" => Activation::CidTrap,
        "hcd" => Activation::Beam,
        _ => return None,
    };
    if !matches!(charge, -1 | 1)
        || charge != g.polarita
        || charge != ion.product_charge
        || mode != ion.activation
        || scan.level != level
        || scan.skip != 0
        || scan.key.len() + 1 != usize::from(level)
        || scan.scans.is_empty()
        || !edge.misure.iter().any(|m| {
            m.tree == scan.id
                && m.level == level
                && m.att == *activation
                && m.n_scans == scan.scans.len()
                && m.ce.to_bits() == energy.to_bits()
                && m.rel.is_finite()
                && m.rel > 0.0
        })
    {
        return None;
    }
    for (id, formula) in [(edge.from, ion.precursor), (edge.to, ion.product)] {
        let node = g.nodes.get(id)?;
        if node.isotope_of.is_some() || node.formula.as_ref()?.choice.as_deref()? != formula {
            return None;
        }
    }
    Some((edge, scan))
}

/// An unsupported first observation has no report. An unverified continuation
/// leaves the direct observation intact, with no linked or sequential evidence.
pub fn observed_report(
    graph: &Graph,
    tree: &Tree,
    first: Acquired<'_>,
    next: Option<Acquired<'_>>,
    candidate: Option<&Mol>,
) -> Option<String> {
    let (edge, scan) = measured(graph, tree, &first, 2)?;
    // Scan indices are unique within the source, even across MS levels.
    // A bad continuation must not erase a valid direct observation.
    let mut contributors = std::collections::BTreeSet::new();
    if !scan.scans.iter().all(|&i| contributors.insert(i))
        || scan.parent.is_some()
        || !graph.radici.contains(&edge.from)
        || graph.ione.as_ref()?.formula != first.ion.precursor
    {
        return None;
    }
    let linked = next.and_then(|a| {
        let (child, ms3) = measured(graph, tree, &a, 3)?;
        // Tree construction may substitute a parent by nominal mass alone.
        // Require the actual path prefix, including activation and energy.
        (edge.isolamento
            && edge.to == child.from
            && ms3.scans.iter().all(|&i| contributors.insert(i))
            && ms3.parent == Some(first.spectrum)
            && ms3.key.starts_with(&scan.key)
            && a.ion.adduct == first.ion.adduct)
            .then_some(Observation::Resolved(a.ion))
    });
    Some(report(
        &Observation::Resolved(first.ion),
        linked.as_ref(),
        candidate,
    ))
}

/// The scan table and index identity used to build this graph and tree.
pub struct Source<'a> {
    pub graph: &'a Graph,
    pub tree: &'a Tree,
    pub scans: &'a [mzlab_core::msngraph::ScanFacts],
    pub sha256_idx: &'a str,
}

impl Source<'_> {
    fn matches(&self, a: &Acquired<'_>) -> bool {
        let Some(node) = self.tree.nodes.get(a.spectrum) else {
            return false;
        };
        // A consensus node can pool scans with the same path across polarities.
        // The graph's majority sign cannot resolve such a mixture.
        node.scans.iter().all(|&i| {
            self.scans.get(i).is_some_and(|s| {
                s.level == node.level
                    && s.polarity == self.graph.polarita
                    && s.charge.is_none_or(|z| z.unsigned_abs() == 1)
            })
        })
    }
}

/// Bind one independently assigned path to its original index. A scan charge
/// describes the selected precursor only. Product charge still comes from the assignment.
pub fn source_report(
    source: &Source<'_>,
    assigned_sha256_idx: &str,
    first: Acquired<'_>,
    next: Option<Acquired<'_>>,
    candidate: Option<&Mol>,
) -> Option<String> {
    if assigned_sha256_idx.len() != 64
        || !assigned_sha256_idx.bytes().all(|b| b.is_ascii_hexdigit())
        || assigned_sha256_idx != source.sha256_idx
        || !source.matches(&first)
    {
        return None;
    }
    observed_report(
        source.graph,
        source.tree,
        first,
        next.filter(|a| source.matches(a)),
        candidate,
    )
}
