//! The groups behind the losses of ONE pooled MS2 spectrum under a formula the user chose for its precursor («if the formula is X»). A pooled spectrum has no
//! scan ancestry, so nothing here is evidence: the key says `basis: "assumed_formula"`, the root formula is the user's, a fragment formula counts only when the
//! strict window alone picks it (the rule of `loss_groups`), and no structure is read. Same rules, same supports and same `gas-loss/1` as `groups_text`.
use super::groups::{basis, resolved, GroupBasis, Setting};
use super::{report, Observation};
use mzlab_core::json::Out;
use mzlab_core::msngraph::{graph_from_peaks, Activation, DirectFragment, Graph, Options};

/// `loss_groups` of a spectrum: `formula` is the neutral formula the user chose, `positive` the polarity (`[M+H]+` or `[M-H]-`), `peaks` (m/z, intensity) the MS2.
/// A spectrum with no arc that a cited rule names gives an empty `arcs`; one whose precursor the formula cannot explain gives `skipped`.
pub fn spectrum_groups(formula: &str, positive: bool, mz: f64, peaks: &[(f64, f64)]) -> String {
    let (adduct, pol) = if positive {
        ("[M+H]+", 1i8)
    } else {
        ("[M-H]-", -1i8)
    };
    let mut o = Out::default();
    o.raw(r#"{"schema":"gas-loss-set/1","ruleset":"fragrules/1","basis":"assumed_formula","if_formula":"#)
        .str(formula)
        .raw(r#","adduct":"#)
        .str(adduct);
    let opts = Options {
        formula: Some(format!("{formula} {adduct}")),
        ..Options::default()
    };
    let g = graph_from_peaks((mz, pol), ("HCD", 0.0), peaks, &opts);
    let root = g
        .spettri
        .first()
        .and_then(|s| s.precursore)
        .and_then(|p| Some((p, resolved(&g, p)?)));
    let Some((prec, root)) = root else {
        o.raw(r#","skipped":"no_root","arcs":[]}"#);
        return o.0;
    };
    let arcs: Vec<(usize, &str)> = g
        .edges
        .iter()
        .filter(|e| e.from == prec)
        .filter_map(|e| Some((e.to, resolved(&g, e.to)?)))
        .collect();
    let set = Setting {
        adduct,
        charge: pol,
        mode: Activation::Beam,
        mol: None,
    };
    o.raw(r#","arcs":["#);
    let mut first = true;
    for &(node, product) in &arcs {
        let edge = DirectFragment {
            precursor: root,
            product,
            adduct,
            product_charge: pol,
            activation: Activation::Beam,
        };
        let text = report(&Observation::Resolved(edge), None, None);
        if text.contains(r#""direct":[]"#) {
            continue;
        }
        o.raw(if first { "" } else { "," });
        first = false;
        o.raw(r#"{"to":"#)
            .str(&format!("n{node}"))
            .raw(r#","mz":"#)
            .num(mzlab_core::json::round(g.nodes[node].mz, 4))
            .raw(r#","report":"#)
            .raw(&text)
            .raw(r#","support":["#);
        let others: Vec<(usize, &str)> = arcs.iter().copied().filter(|a| a.0 != node).collect();
        support(&mut o, &g, &basis(root, (node, product), &others, &set));
        o.raw("]}");
    }
    o.raw("]}");
    o.0
}

/// The `support` items of one arc: each group with the rules of the arc that name it and the other ions that point to it.
fn support(o: &mut Out, g: &Graph, groups: &[GroupBasis]) {
    for (i, b) in groups.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" });
        let own: Vec<&str> = b.own.iter().map(|r| r.id.as_str()).collect();
        o.raw(r#"{"group":"#)
            .str(b.group)
            .raw(r#","own_rules":"#)
            .strs(&own);
        o.raw(r#","weak_only":"#)
            .raw(if b.weak_only() { "true" } else { "false" });
        o.raw(r#","ions":["#);
        for (k, (n, rs)) in b.ions.iter().enumerate() {
            o.raw(if k > 0 { "," } else { "" });
            let ids: Vec<&str> = rs
                .iter()
                .map(|r| r.id.as_str())
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .collect();
            o.raw(r#"{"to":"#)
                .str(&format!("n{n}"))
                .raw(r#","mz":"#)
                .num(mzlab_core::json::round(g.nodes[*n].mz, 4))
                .raw(r#","loss":"#)
                .str(&rs[0].formula)
                .raw(r#","rules":"#)
                .strs(&ids)
                .raw("}");
        }
        o.raw("]}");
    }
}
