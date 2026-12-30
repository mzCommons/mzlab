//! Gas-phase evidence for one observed fragment path, independent of TP changes and scoring.
//! The caller supplies one record per observed ion, not one record per candidate rule.
mod groups;
mod observed;
mod spectrum;
pub use groups::{basis, groups_text, resolved, weak, GroupBasis, Setting};
pub use observed::{observed_report, source_report, Acquired, Source};
pub use spectrum::spectrum_groups;

use super::graph::Mol;
use super::rules::{check_loss, LossSupport};
use mzlab_core::json::Out;
use mzlab_core::msngraph::{tabella_regole, Activation, DirectFragment, Rule};

/// A nominal observation never supplies a formula to the rule lookup.
pub enum Observation<'a> {
    Nominal,
    /// Independently supported ion compositions, including the adduct.
    Resolved(DirectFragment<'a>),
}

fn observation(out: &mut Out, obs: &Observation<'_>) {
    match obs {
        Observation::Nominal => {
            out.raw(r#"{"resolution":"nominal"}"#);
        }
        Observation::Resolved(edge) => {
            out.raw(r#"{"resolution":"resolved","precursor":"#)
                .str(edge.precursor)
                .raw(r#","product":"#)
                .str(edge.product)
                .raw(r#","adduct":"#)
                .str(edge.adduct)
                .raw(r#","product_charge":"#)
                .int(i64::from(edge.product_charge))
                .raw(r#","activation":"#)
                .str(match edge.activation {
                    Activation::CidTrap => "cid_trap",
                    Activation::Beam => "beam",
                    Activation::Both => "unspecified",
                })
                .raw("}");
        }
    }
}

fn rule(out: &mut Out, r: &Rule) {
    out.raw(r#"{"id":"#)
        .str(&r.id)
        .raw(r#","loss":"#)
        .str(&r.formula)
        .raw(r#","all_groups":"#)
        .strs(&r.all_groups)
        .raw(r#","any_groups":"#)
        .strs(&r.any_groups)
        .raw(r#","excludes":"#)
        .strs(&r.excludes);
    if let Some(site) = &r.site {
        out.raw(r#","site_predicate":"#).str(site);
    }
    out.raw(r#","why":"#).str(&r.perche).raw(r#","refs":["#);
    for (i, source) in r.refs.iter().enumerate() {
        if i > 0 {
            out.raw(",");
        }
        out.raw(r#"{"key":"#)
            .str(&source.key)
            .raw(r#","check":"#)
            .str(&source.check);
        if let Some(doi) = &source.doi {
            out.raw(r#","doi":"#).str(doi);
        }
        if let Some(pmid) = &source.pmid {
            out.raw(r#","pmid":"#).str(pmid);
        }
        out.raw("}");
    }
    out.raw("]}");
}

/// One MS2 edge and optionally its independently linked MS3 edge. Never pass two
/// peaks of a single spectrum. References in `after` point into the direct rules,
/// so a sequential explanation never counts its source ion a second time.
pub fn report(
    first: &Observation<'_>,
    linked: Option<&Observation<'_>>,
    candidate: Option<&Mol>,
) -> String {
    let table = tabella_regole();
    let mut out = Out::default();
    out.raw(r#"{"schema":"gas-loss/1","ruleset":"fragrules/1","caveats":["rearrangement_possible","no_site_assignment","absence_not_exclusion"],"first":"#);
    observation(&mut out, first);
    if let Some(next) = linked {
        out.raw(r#","linked":"#);
        observation(&mut out, next);
    }
    out.raw(r#","direct":["#);
    if let Observation::Resolved(edge) = first {
        for (i, (r, support)) in check_loss(table, edge, candidate).into_iter().enumerate() {
            if i > 0 {
                out.raw(",");
            }
            out.raw(r#"{"support":"#)
                .str(match support {
                    LossSupport::Compatible => "compatible",
                    LossSupport::Incompatible => "incompatible",
                    LossSupport::NoPredicate => "no_predicate",
                    LossSupport::Unchecked => "unchecked",
                })
                .raw(r#","rule":"#);
            rule(&mut out, r);
            out.raw("}");
        }
    }
    out.raw(r#"],"sequential":["#);
    if let (Observation::Resolved(a), Some(Observation::Resolved(b))) = (first, linked) {
        for (i, (dependent, sources)) in table.sequential_loss_hints(a, b).into_iter().enumerate() {
            if i > 0 {
                out.raw(",");
            }
            let ids: Vec<_> = sources.iter().map(|r| r.id.as_str()).collect();
            out.raw(r#"{"after":"#).strs(&ids).raw(r#","rule":"#);
            rule(&mut out, dependent);
            out.raw("}");
        }
    }
    out.raw("]}");
    out.0
}
