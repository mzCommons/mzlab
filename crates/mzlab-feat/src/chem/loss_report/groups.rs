//! The key `loss_groups` of an `msn-graph/1` (`--loss-groups`, query `loss_groups=1`): for every arc measured in an MS2 scan of the root, the gas-phase report
//! `gas-loss/1` of its loss, and for a loss that continues in an MS3 scan the report of the linked path. Only formulas the graph did not borrow from the loss
//! itself are used, and only with an adduct the user named: a missing input leaves the key with a reason and no report, never a guess.
use super::{source_report, Acquired, Source};
use crate::chem::graph::Mol;
use mzlab_core::error::Result;
use mzlab_core::json::Out;
use mzlab_core::msngraph::{named_adduct, with_loss_groups, Activation, DirectFragment, Graph, Options};

/// The formula of node `i` when nothing but its mass chose it: the root, the user's pick, or the only candidate of the strict window.
/// A candidate a known loss let into the wide window is not independent of the loss it would explain.
fn resolved(g: &Graph, i: usize) -> Option<&str> {
    let f = g.nodes.get(i)?.formula.as_ref()?;
    let choice = f.choice.as_deref()?;
    let fresh = match f.provenance? {
        "root" | "user" => true,
        "single" => f
            .candidates
            .iter()
            .any(|c| c.formula == choice && c.prove.is_empty()),
        _ => false,
    };
    fresh.then_some(choice)
}

fn activation(att: &str) -> Option<Activation> {
    match att.to_ascii_lowercase().as_str() {
        "cid" => Some(Activation::CidTrap),
        "hcd" => Some(Activation::Beam),
        _ => None,
    }
}

/// `graph` with the key `loss_groups`; `candidate` is the structure of the user, when there is one (`--smiles`).
pub fn groups_text(graph: &str, g: &Graph, o: &Options) -> Result<String> {
    let mut out = Out::default();
    out.raw(r#"{"schema":"gas-loss-set/1","ruleset":"fragrules/1","#);
    let adduct = o.formula.as_deref().and_then(named_adduct);
    let skipped = match (&g.kept, &g.ione, adduct) {
        (None, _, _) => Some("no_source"),
        (_, None, _) => Some("no_root_formula"),
        (_, _, None) => Some("no_adduct"),
        _ => None,
    };
    if let Some(reason) = skipped {
        out.raw(r#""skipped":"#).str(reason).raw(r#","items":[]}"#);
        return Ok(with_loss_groups(graph, &out.0));
    }
    let (Some(kept), Some(adduct)) = (g.kept.as_deref(), adduct) else {
        unreachable!("checked above")
    };
    let mol = o.smiles.as_deref().and_then(|s| Mol::parse(s).ok());
    let source = Source {
        graph: g,
        tree: &kept.tree,
        scans: &kept.scans,
        sha256_idx: &kept.sha256_idx,
    };
    out.raw(r#""adduct":"#)
        .str(adduct)
        .raw(r#","structure":"#)
        .raw(if mol.is_some() { "true" } else { "false" })
        .raw(r#","items":["#);
    let mut comma = false;
    for (ei, e) in g.edges.iter().enumerate() {
        let (Some(from), Some(to)) = (resolved(g, e.from), resolved(g, e.to)) else {
            continue;
        };
        let mut seen: Vec<&str> = Vec::new();
        for m in e.misure.iter().filter(|m| m.level == 2) {
            if seen.contains(&m.att.as_str()) {
                continue;
            }
            let (Some(mode), Some(spectrum)) = (
                activation(&m.att),
                kept.tree.nodes.iter().position(|n| n.id == m.tree),
            ) else {
                continue;
            };
            seen.push(&m.att);
            let ion = |precursor, product| DirectFragment {
                precursor,
                product,
                adduct,
                product_charge: g.polarita,
                activation: mode,
            };
            let first = || Acquired {
                edge: ei,
                spectrum,
                ion: ion(from, to),
            };
            let report = |next: Option<Acquired<'_>>| {
                source_report(&source, &kept.sha256_idx, first(), next, mol.as_ref())
            };
            let mut push = |via: Option<(usize, &str)>, text: String| {
                out.raw(if comma { "," } else { "" });
                comma = true;
                out.raw(r#"{"from":"#)
                    .str(&format!("n{}", e.from))
                    .raw(r#","to":"#)
                    .str(&format!("n{}", e.to))
                    .raw(r#","tree":"#)
                    .str(&m.tree)
                    .raw(r#","activation":"#)
                    .str(&m.att.to_ascii_lowercase());
                if let Some((to_ms3, tree)) = via {
                    out.raw(r#","via":{"to":"#)
                        .str(&format!("n{to_ms3}"))
                        .raw(r#","tree":"#)
                        .str(tree)
                        .raw("}");
                }
                out.raw(r#","report":"#).raw(&text).raw("}");
            };
            let Some(direct) = report(None) else { continue };
            push(None, direct);
            // a step is followed only when its product was isolated for an MS3 scan
            for (e3, m3, c) in continuation(g, e.to, ei).into_iter().filter(|_| e.isolamento) {
                let (Some(mode3), Some(spectrum3), Some(product)) = (
                    activation(&m3.att),
                    kept.tree.nodes.iter().position(|n| n.id == m3.tree),
                    resolved(g, c),
                ) else {
                    continue;
                };
                let next = Acquired {
                    edge: e3,
                    spectrum: spectrum3,
                    ion: DirectFragment {
                        activation: mode3,
                        ..ion(to, product)
                    },
                };
                if let Some(text) = report(Some(next)).filter(|t| t.contains(r#","linked":{"#)) {
                    push(Some((c, &m3.tree)), text);
                }
            }
        }
    }
    out.raw("]}");
    Ok(with_loss_groups(graph, &out.0))
}

/// The arcs that leave `from` in an MS3 scan: (arc index, its MS3 measurement, node of the product).
fn continuation(
    g: &Graph,
    from: usize,
    first: usize,
) -> Vec<(usize, &mzlab_core::msngraph::Measure, usize)> {
    g.edges
        .iter()
        .enumerate()
        .filter(|(i, e)| *i != first && e.from == from)
        .flat_map(|(i, e)| {
            e.misure
                .iter()
                .filter(|m| m.level == 3)
                .map(move |m| (i, m, e.to))
        })
        .collect()
}
