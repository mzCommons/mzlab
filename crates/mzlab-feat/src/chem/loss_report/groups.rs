//! The key `loss_groups` of an `msn-graph/1` (`--loss-groups`, query `loss_groups=1`): for every arc measured in an MS2 scan of the root, the gas-phase report
//! `gas-loss/1` of its loss, and for a loss that continues in an MS3 scan the report of the linked path. Only formulas the graph did not borrow from the loss
//! itself are used, and only with an adduct the user named: a missing input leaves the key with a reason and no report, never a guess.
use super::{source_report, Acquired, Source};
use crate::chem::graph::Mol;
use mzlab_core::error::Result;
use mzlab_core::json::Out;
use mzlab_core::msngraph::{
    named_adduct, with_loss_groups, Activation, DirectFragment, Graph, Kept, Measure, Options,
};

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

/// What every arc is checked against.
struct Ctx<'a> {
    g: &'a Graph,
    kept: &'a Kept,
    adduct: &'static str,
    mol: Option<Mol>,
}

impl Ctx<'_> {
    fn ion<'a>(
        &self,
        precursor: &'a str,
        product: &'a str,
        mode: Activation,
    ) -> DirectFragment<'a> {
        DirectFragment {
            precursor,
            product,
            adduct: self.adduct,
            product_charge: self.g.polarita,
            activation: mode,
        }
    }

    fn report(&self, first: Acquired<'_>, next: Option<Acquired<'_>>) -> Option<String> {
        let source = Source {
            graph: self.g,
            tree: &self.kept.tree,
            scans: &self.kept.scans,
            sha256_idx: &self.kept.sha256_idx,
        };
        source_report(
            &source,
            &self.kept.sha256_idx,
            first,
            next,
            self.mol.as_ref(),
        )
    }

    fn spectrum(&self, m: &Measure) -> Option<usize> {
        self.kept.tree.nodes.iter().position(|n| n.id == m.tree)
    }

    /// The MS3 steps that continue the arc `first` (arc index, its MS3 measurement, node of the product); only a step whose product was isolated has any.
    fn continuation(&self, first: usize) -> Vec<(usize, &Measure, usize)> {
        let e = &self.g.edges[first];
        if !e.isolamento {
            return Vec::new();
        }
        let steps = self.g.edges.iter().enumerate();
        steps
            .filter(|(i, x)| *i != first && x.from == e.to)
            .flat_map(|(i, x)| {
                let ms3 = x.misure.iter().filter(|m| m.level == 3);
                ms3.map(move |m| (i, m, x.to))
            })
            .collect()
    }
}

/// One item of the key: the arc, its activation, the MS3 step that continues it (if any) and the report.
fn item(
    out: &mut Out,
    first: (usize, &Measure),
    via: Option<(usize, &Measure)>,
    text: &str,
    g: &Graph,
) {
    let e = &g.edges[first.0];
    out.raw(r#"{"from":"#)
        .str(&format!("n{}", e.from))
        .raw(r#","to":"#)
        .str(&format!("n{}", e.to))
        .raw(r#","tree":"#)
        .str(&first.1.tree)
        .raw(r#","activation":"#)
        .str(&first.1.att.to_ascii_lowercase());
    if let Some((e3, m3)) = via {
        out.raw(r#","via":{"to":"#)
            .str(&format!("n{}", g.edges[e3].to))
            .raw(r#","tree":"#)
            .str(&m3.tree)
            .raw("}");
    }
    out.raw(r#","report":"#).raw(text).raw("}");
}

/// The items of one arc: its direct report per activation, then one per MS3 step that the scan ancestry confirms.
fn arc_items(c: &Ctx<'_>, ei: usize, out: &mut Out, comma: &mut bool) {
    let e = &c.g.edges[ei];
    let (Some(from), Some(to)) = (resolved(c.g, e.from), resolved(c.g, e.to)) else {
        return;
    };
    let mut seen: Vec<&str> = Vec::new();
    let mut put = |first: (usize, &Measure), via: Option<(usize, &Measure)>, text: &str| {
        out.raw(if *comma { "," } else { "" });
        *comma = true;
        item(out, first, via, text, c.g);
    };
    for m in e.misure.iter().filter(|m| m.level == 2) {
        let (Some(mode), Some(spectrum)) = (activation(&m.att), c.spectrum(m)) else {
            continue;
        };
        if seen.contains(&m.att.as_str()) {
            continue;
        }
        seen.push(&m.att);
        let first = || Acquired {
            edge: ei,
            spectrum,
            ion: c.ion(from, to, mode),
        };
        let Some(direct) = c.report(first(), None) else {
            continue;
        };
        put((ei, m), None, &direct);
        for (e3, m3, child) in c.continuation(ei) {
            let (Some(mode3), Some(spectrum3), Some(product)) =
                (activation(&m3.att), c.spectrum(m3), resolved(c.g, child))
            else {
                continue;
            };
            let next = Acquired {
                edge: e3,
                spectrum: spectrum3,
                ion: c.ion(to, product, mode3),
            };
            if let Some(text) = c
                .report(first(), Some(next))
                .filter(|t| t.contains(r#","linked":{"#))
            {
                put((ei, m), Some((e3, m3)), &text);
            }
        }
    }
}

/// `graph` with the key `loss_groups`; the structure of the user (`--smiles`), when there is one, tells for each rule whether it has the groups.
pub fn groups_text(graph: &str, g: &Graph, o: &Options) -> Result<String> {
    let mut out = Out::default();
    out.raw(r#"{"schema":"gas-loss-set/1","ruleset":"fragrules/1","#);
    let adduct = o.formula.as_deref().and_then(named_adduct);
    let (Some(kept), Some(_), Some(adduct)) = (g.kept.as_deref(), &g.ione, adduct) else {
        let reason = match (&g.kept, &g.ione) {
            (None, _) => "no_source",
            (_, None) => "no_root_formula",
            _ => "no_adduct",
        };
        out.raw(r#""skipped":"#).str(reason).raw(r#","items":[]}"#);
        return Ok(with_loss_groups(graph, &out.0));
    };
    let mol = o.smiles.as_deref().and_then(|s| Mol::parse(s).ok());
    out.raw(r#""adduct":"#)
        .str(adduct)
        .raw(r#","structure":"#)
        .raw(if mol.is_some() { "true" } else { "false" })
        .raw(r#","items":["#);
    let ctx = Ctx {
        g,
        kept,
        adduct,
        mol,
    };
    let mut comma = false;
    for ei in 0..g.edges.len() {
        arc_items(&ctx, ei, &mut out, &mut comma);
    }
    out.raw("]}");
    Ok(with_loss_groups(graph, &out.0))
}
