//! The numbers of `mzlab-cli msn rules` for ONE library spectrum: how many of its peaks the graph explains by sub-formulas, by the rules of the formula
//! and by the rules of the structure, with the rules that fired; the same on the three decoys (rewired structure, the spectrum of another record,
//! losses shifted). Computed with the engine of the page (`msngrafo`), never a verdict.

use std::collections::BTreeMap;

use mzlab_core::json::Out;
use mzlab_core::msngraph::{
    graph_from_peaks, tabella_regole, valuta_regole, Evaluation, Expectation, Graph, Options, Rule,
    RuleParams,
};
use mzlab_core::msngraph::{named_adduct, Activation};
use mzlab_feat::chem::graph::Mol;
use mzlab_feat::chem::loss_report::{basis, resolved, weak, Setting};
use mzlab_feat::chem::rules::{check_loss, expected_mol, LossSupport};

/// Shift of the losses of the third decoy, Da (no loss of the table is near it).
pub const SHIFT_LOSSES: f64 = 0.0137;

/// A record ready to be judged: the ion as the graph reads it, the activation and the peaks.
pub struct Registry {
    pub id: String,
    pub layer_name: &'static str,
    pub pol: i8,
    pub prec: f64,
    pub ce: f64,
    /// `CID` (trap type) or `HCD` (beam type).
    pub att: &'static str,
    pub ione: String,
    pub smiles: String,
    pub peaks: Vec<(f64, f64)>,
}

/// Peaks explained by (a) sub-formulas, (b) + rules of the formula, (c) + rules of the structure: counts and % of the base peak, and the rules that fired
/// (peaks per rule id).
#[derive(Default)]
pub struct Measure {
    pub n: usize,
    pub total: f64,
    pub a: (usize, f64),
    pub b: (usize, f64),
    pub c: (usize, f64),
    pub rules: BTreeMap<String, usize>,
}

impl Measure {
    pub fn json(&self, o: &mut Out, with_rules: bool) {
        let n = |x: f64| mzlab_core::json::round(x, 2) + 0.0;
        o.raw("{\"n\":").int(self.n as i64);
        o.raw(",\"it\":").num(n(self.total));
        o.raw(",\"a\":").int(self.a.0 as i64);
        o.raw(",\"ia\":").num(n(self.a.1));
        if with_rules {
            o.raw(",\"b\":").int(self.b.0 as i64);
            o.raw(",\"ib\":").num(n(self.b.1));
            o.raw(",\"c\":").int(self.c.0 as i64);
            o.raw(",\"ic\":").num(n(self.c.1));
            o.raw(",\"r\":{");
            for (i, (k, v)) in self.rules.iter().enumerate() {
                o.raw(if i > 0 { "," } else { "" })
                    .str(k)
                    .raw(":")
                    .int(*v as i64);
            }
            o.raw("}");
        }
        o.raw("}");
    }
}

fn options(r: &Registry, rules: bool, expected: &[Expectation]) -> Options {
    Options {
        formula: Some(r.ione.clone()),
        regole: rules.then(RuleParams::default),
        attese: expected.to_vec(),
        ..Options::default()
    }
}

fn graph(r: &Registry, peaks: &[(f64, f64)], o: &Options) -> Graph {
    graph_from_peaks((r.prec, r.pol), (r.att, r.ce), peaks, o)
}

/// The fragment peaks of the spectrum of the graph with their node (the peak of the precursor itself is not a fragment): (% of base peak, node).
fn frammenti(g: &Graph) -> Vec<(f64, Option<usize>)> {
    let Some(s) = g.spettri.first() else {
        return vec![];
    };
    s.picchi
        .iter()
        .filter(|p| p.2.is_none() || p.2 != s.precursore)
        .map(|p| (p.1, p.2))
        .collect()
}

/// Peaks that a rule explains (an arc with a rule, a composite loss or an ion rule on the node): count, intensity, and the rules.
fn with_rule(g: &Graph, v: &Evaluation, rules: &mut BTreeMap<String, usize>) -> (usize, f64) {
    let Some(prec) = g.spettri.first().and_then(|s| s.precursore) else {
        return (0, 0.0);
    };
    let (mut n, mut it) = (0, 0.0);
    for (rel, node) in frammenti(g) {
        let Some(found_node) = node else { continue };
        let ids = peak_ids(g, v, prec, found_node);
        if !ids.is_empty() {
            n += 1;
            it += rel;
        }
        for id in ids {
            *rules.entry(id).or_default() += 1;
        }
    }
    (n, it)
}

fn peak_ids(g: &Graph, v: &Evaluation, prec: usize, node: usize) -> Vec<String> {
    let mut ids: Vec<String> = vec![];
    if let Some(i) = g.edges.iter().position(|x| x.from == prec && x.to == node) {
        ids.extend(v.edges[i].rules.iter().map(|r| r.id.to_string()));
        ids.extend(v.edges[i].composta.iter().map(|(x, y)| format!("{x}+{y}")));
    }
    ids.extend(
        v.ions
            .iter()
            .filter(|x| x.node == node)
            .map(|x| x.regola.to_string()),
    );
    ids.sort();
    ids.dedup();
    ids
}

/// The three counts of the record on `picchi`, with the expectations of a structure (`expected`; the rules are evaluated only with `rules`).
pub fn measure(
    r: &Registry,
    peaks: &[(f64, f64)],
    expected: &[Expectation],
    rules: bool,
) -> Measure {
    let ga = graph(r, peaks, &options(r, false, &[]));
    let fr = frammenti(&ga);
    let mut m = Measure {
        n: fr.len(),
        total: fr.iter().map(|p| p.0).sum(),
        a: (
            fr.iter().filter(|p| p.1.is_some()).count(),
            fr.iter().filter(|p| p.1.is_some()).map(|p| p.0).sum(),
        ),
        ..Measure::default()
    };
    if rules {
        let (ob, oc) = (options(r, true, &[]), options(r, true, expected));
        let (gb, gc) = (graph(r, peaks, &ob), graph(r, peaks, &oc));
        let p = RuleParams::default();
        m.b = with_rule(&gb, &valuta_regole(&gb, &ob, &p), &mut BTreeMap::new());
        m.c = with_rule(&gc, &valuta_regole(&gc, &oc, &p), &mut m.rules);
    }
    m
}

/// The expectations of the structure of the record (`None` when the SMILES cannot be read).
pub fn registry_expectations(r: &Registry) -> Option<Vec<Expectation>> {
    let m = Mol::parse(&r.smiles).ok()?;
    Some(expected_mol(&m, tabella_regole()))
}

/// FNV-1a of the id: a seed per record that does not depend on the order of the batch.
pub fn seed_of(seed: u64, id: &str) -> u64 {
    id.bytes().fold(seed ^ 0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)
    })
}

/// The peaks with the losses moved by `SPOSTA_PERDITE` (every peak below the precursor; the precursor stays).
pub fn shifted_peaks(r: &Registry) -> Vec<(f64, f64)> {
    r.peaks
        .iter()
        .map(|&(m, i)| {
            (
                if m < r.prec - 0.5 {
                    m - SHIFT_LOSSES
                } else {
                    m
                },
                i,
            )
        })
        .collect()
}

/// The decoys of a record: (rewired structure, spectrum of another record, losses shifted). The structure decoy is evaluated only for (c).
pub struct Decoy {
    pub structure: Option<Measure>,
    pub spectrum: Option<Measure>,
    pub losses: Measure,
}

pub fn decoy(
    r: &Registry,
    seed: u64,
    other: Option<&[(f64, f64)]>,
    expected: &[Expectation],
) -> Decoy {
    let structure = Mol::parse(&r.smiles).ok().map(|m| {
        let d = expected_mol(&m.rimescola(seed_of(seed, &r.id)), tabella_regole());
        measure(r, &r.peaks, &d, true)
    });
    Decoy {
        structure,
        spectrum: other.map(|p| measure(r, p, expected, true)),
        losses: measure(r, &shifted_peaks(r), expected, true),
    }
}

/// `{"rules":[{"id","weak","s"}...` of one arc: the cited rules for its loss and how the structure stands against each (`s`: c, i, n or u).
fn write_rules(o: &mut Out, hints: &[(&Rule, LossSupport)]) {
    o.raw("{\"rules\":[");
    for (i, (rule, support)) in hints.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" })
            .raw("{\"id\":")
            .str(&rule.id);
        o.raw(",\"weak\":")
            .raw(if weak(rule) { "true" } else { "false" });
        o.raw(",\"s\":").str(match support {
            LossSupport::Compatible => "c",
            LossSupport::Incompatible => "i",
            LossSupport::NoPredicate => "n",
            LossSupport::Unchecked => "u",
        });
        o.raw("}");
    }
}

/// The groups behind each loss of the precursor of a record whose fragment formulas the strict window alone chose (the rule of `loss_groups`): per arc the
/// rules that name the loss with what the true structure says of each, and per group whether the structure has it and how many other ions point to it.
/// `sat` lists the rules whose predicate the structure satisfies. Numbers for the validation of the groups, never a verdict; a record whose ion or structure
/// cannot be read gives empty lists.
pub fn groups(r: &Registry) -> String {
    let mut o = Out::default();
    let g = graph(r, &r.peaks, &options(r, false, &[]));
    let (Some(mol), Some(adduct), Some(prec)) = (
        Mol::parse(&r.smiles).ok(),
        named_adduct(&r.ione),
        g.spettri.first().and_then(|s| s.precursore),
    ) else {
        return "{\"sat\":[],\"arcs\":[]}".into();
    };
    let Some(root) = resolved(&g, prec) else {
        return "{\"sat\":[],\"arcs\":[]}".into();
    };
    // the rules whose predicate the structure satisfies, loss or no loss: the base rate of each rule
    let mut sat: Vec<String> = expected_mol(&mol, tabella_regole())
        .into_iter()
        .map(|x| x.rule)
        .collect();
    sat.sort();
    sat.dedup();
    o.raw("{\"sat\":").strs(&sat).raw(",\"arcs\":[");
    let mode = if r.att == "CID" {
        Activation::CidTrap
    } else {
        Activation::Beam
    };
    let arcs: Vec<(usize, &str)> = g
        .edges
        .iter()
        .filter(|e| e.from == prec)
        .filter_map(|e| Some((e.to, resolved(&g, e.to)?)))
        .collect();
    let set = Setting {
        adduct,
        charge: g.polarita,
        mode,
        mol: Some(&mol),
    };
    let mut first = true;
    for &(node, product) in &arcs {
        let ion = mzlab_core::msngraph::DirectFragment {
            precursor: root,
            product,
            adduct,
            product_charge: g.polarita,
            activation: mode,
        };
        let hints = check_loss(tabella_regole(), &ion, Some(&mol));
        if hints.is_empty() {
            continue;
        }
        o.raw(if first { "" } else { "," });
        first = false;
        write_rules(&mut o, &hints);
        o.raw("],\"groups\":[");
        let others: Vec<(usize, &str)> = arcs.iter().copied().filter(|a| a.0 != node).collect();
        for (i, b) in basis(root, (node, product), &others, &set)
            .iter()
            .enumerate()
        {
            o.raw(if i > 0 { "," } else { "" })
                .raw("{\"g\":")
                .str(b.group);
            o.raw(",\"in\":").raw(if b.in_structure == Some(true) {
                "true"
            } else {
                "false"
            });
            o.raw(",\"weak\":")
                .raw(if b.weak_only() { "true" } else { "false" });
            o.raw(",\"k\":").int(b.ions.len() as i64).raw("}");
        }
        o.raw("]}");
    }
    o.raw("]}");
    o.0
}
