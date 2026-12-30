//! The key `loss_groups` of an `msn-graph/1` (`--loss-groups`, query `loss_groups=1`): for every arc measured in an MS2 scan of the root, the gas-phase report
//! `gas-loss/1` of its loss, and for a loss that continues in an MS3 scan the report of the linked path. Only formulas the graph did not borrow from the loss
//! itself are used, and only with an adduct the user named: a missing input leaves the key with a reason and no report, never a guess.
use super::{source_report, Acquired, Source};
use crate::chem::graph::Mol;
use crate::chem::rules::check_loss;
use mzlab_core::error::Result;
use mzlab_core::json::Out;
use mzlab_core::msngraph::{
    named_adduct, tabella_regole, with_loss_groups, Activation, DirectFragment, Graph, Kept,
    Measure, Options, Rule,
};
use std::collections::BTreeMap;

/// Water, ammonia and carbon dioxide leave almost any molecule: a rule for one of them never makes a group likely on its own, and as another ion's
/// support it counts for nothing.
const WEAK: [&str; 3] = ["H2O", "NH3", "CO2"];

pub fn weak(r: &Rule) -> bool {
    WEAK.contains(&r.formula.as_str())
}

fn groups_of(r: &'static Rule) -> impl Iterator<Item = &'static str> {
    r.all_groups.iter().chain(&r.any_groups).map(String::as_str)
}

/// The formula of node `i` when nothing but its mass chose it: the root, the user's pick, or the only candidate of the strict window.
/// A candidate a known loss let into the wide window is not independent of the loss it would explain.
pub fn resolved(g: &Graph, i: usize) -> Option<&str> {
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

/// A group a loss may come from: the arc's rules that name it, whether the entered structure has it, and the other ions of the scan that a rule naming it
/// also explains (node index, rules).
pub struct GroupBasis {
    pub group: &'static str,
    pub own: Vec<&'static Rule>,
    pub in_structure: Option<bool>,
    pub ions: BTreeMap<usize, Vec<&'static Rule>>,
}

impl GroupBasis {
    /// Every rule of the arc that names the group is a loss of water, ammonia or carbon dioxide.
    pub fn weak_only(&self) -> bool {
        self.own.iter().all(|r| weak(r))
    }
}

/// What a loss is checked against: the adduct and the charge of the ions, the activation and the structure of the user.
pub struct Setting<'a> {
    pub adduct: &'static str,
    pub charge: i8,
    pub mode: Activation,
    pub mol: Option<&'a Mol>,
}

/// The groups the loss `root` to `target` may come from, each with the other arcs of the root (`others`, one per ion, in the same scan) whose cited
/// rules name it: each ion once, however many rules name it, never the arc itself, and never through a loss of water, ammonia or carbon dioxide.
/// Sorted by group; `others` that are not an arc of this root or hold the same node as `target` are the caller's to leave out.
pub fn basis(
    root: &str,
    target: (usize, &str),
    others: &[(usize, &str)],
    set: &Setting<'_>,
) -> Vec<GroupBasis> {
    let table = tabella_regole();
    let rules = |product: &str| {
        let ion = DirectFragment {
            precursor: root,
            product,
            adduct: set.adduct,
            product_charge: set.charge,
            activation: set.mode,
        };
        check_loss(table, &ion, set.mol)
    };
    let present = set.mol.map(Mol::groups_ext);
    let mut groups: BTreeMap<&'static str, GroupBasis> = BTreeMap::new();
    for (r, _) in rules(target.1) {
        for g in groups_of(r) {
            let b = groups.entry(g).or_insert_with(|| GroupBasis {
                group: g,
                own: Vec::new(),
                in_structure: present.as_ref().map(|p| p.contains(&g)),
                ions: BTreeMap::new(),
            });
            b.own.push(r);
        }
    }
    for &(node, product) in others.iter().filter(|o| o.0 != target.0) {
        for (r, _) in rules(product).into_iter().filter(|(r, _)| !weak(r)) {
            for g in groups_of(r) {
                if let Some(b) = groups.get_mut(g) {
                    b.ions.entry(node).or_default().push(r);
                }
            }
        }
    }
    groups.into_values().collect()
}

impl Ctx<'_> {
    /// The `support` of an arc of the root measured in an MS2 scan: the other arcs of the same scan that the scan ancestry confirms. A continuation in
    /// MS3 is the same ion seen again, so it adds nothing here.
    fn support(&self, ei: usize, m: &Measure, mode: Activation) -> Option<String> {
        let e = &self.g.edges[ei];
        let (from, to) = (resolved(self.g, e.from)?, resolved(self.g, e.to)?);
        let spectrum = self.spectrum(m)?;
        let mut others: Vec<(usize, &str)> = Vec::new();
        for (oi, other) in self.g.edges.iter().enumerate() {
            let same_scan = other
                .misure
                .iter()
                .any(|x| x.level == 2 && x.tree == m.tree);
            let Some(product) = resolved(self.g, other.to) else {
                continue;
            };
            if oi == ei || other.to == e.to || other.from != e.from || !same_scan {
                continue;
            }
            let seen = Acquired {
                edge: oi,
                spectrum,
                ion: self.ion(from, product, mode),
            };
            if self.report(seen, None).is_some() {
                others.push((other.to, product));
            }
        }
        let set = Setting {
            adduct: self.adduct,
            charge: self.g.polarita,
            mode,
            mol: self.mol.as_ref(),
        };
        let mut out = Out::default();
        out.raw("[");
        for (i, b) in basis(from, (e.to, to), &others, &set).iter().enumerate() {
            out.raw(if i > 0 { "," } else { "" });
            out.raw(r#"{"group":"#).str(b.group).raw(r#","own_rules":"#);
            let own: Vec<&str> = b.own.iter().map(|r| r.id.as_str()).collect();
            out.strs(&own).raw(r#","weak_only":"#);
            out.raw(if b.weak_only() { "true" } else { "false" });
            out.raw(r#","in_structure":"#).raw(match b.in_structure {
                Some(true) => "true",
                Some(false) => "false",
                None => "null",
            });
            out.raw(r#","ions":["#);
            for (k, (node, rs)) in b.ions.iter().enumerate() {
                out.raw(if k > 0 { "," } else { "" });
                let ids: Vec<&str> = rs
                    .iter()
                    .map(|r| r.id.as_str())
                    .collect::<std::collections::BTreeSet<_>>()
                    .into_iter()
                    .collect();
                out.raw(r#"{"to":"#)
                    .str(&format!("n{node}"))
                    .raw(r#","loss":"#)
                    .str(&rs[0].formula)
                    .raw(r#","rules":"#)
                    .strs(&ids)
                    .raw("}");
            }
            out.raw("]}");
        }
        out.raw("]");
        Some(out.0)
    }
}

/// One item of the key: the arc, its activation, the MS3 step that continues it (if any) and the report.
fn item(
    out: &mut Out,
    first: (usize, &Measure),
    via: Option<(usize, &Measure)>,
    text: &str,
    support: Option<&str>,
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
    out.raw(r#","report":"#).raw(text);
    if let Some(s) = support {
        out.raw(r#","support":"#).raw(s);
    }
    out.raw("}");
}

/// The items of one arc: its direct report per activation, then one per MS3 step that the scan ancestry confirms.
fn arc_items(c: &Ctx<'_>, ei: usize, out: &mut Out, comma: &mut bool) {
    let e = &c.g.edges[ei];
    let (Some(from), Some(to)) = (resolved(c.g, e.from), resolved(c.g, e.to)) else {
        return;
    };
    let mut seen: Vec<&str> = Vec::new();
    let mut put = |first: (usize, &Measure),
                   via: Option<(usize, &Measure)>,
                   text: &str,
                   support: Option<&str>| {
        out.raw(if *comma { "," } else { "" });
        *comma = true;
        item(out, first, via, text, support, c.g);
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
        let support = c.support(ei, m, mode);
        put((ei, m), None, &direct, support.as_deref());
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
                put((ei, m), Some((e3, m3)), &text, None);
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
