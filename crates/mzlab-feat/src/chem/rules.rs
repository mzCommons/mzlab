//! The structure side of the rules of `fragrules/1`: which rules of the table the structure of the user satisfies (required and excluded groups, the
//! named `site`) and the products they expect (`regole_site`). The core (`mzlab_core::msngraph`) matches those products against the graph; used by
//! `mzlab-cli msn graph --rules` and the `.wasm` `msngrafo`. Evidence with a reason, never a verdict; `regole_tp/3` does not use it.

use super::graph::Mol;
use super::rules_site::{NEW_GROUPS, SITES};
use mzlab_core::error::Result;
use mzlab_core::msngraph::{
    tabella_regole, DirectFragment, Expectation, Options, Rule, Table, Tipo,
};

/// The rules whose structure conditions hold for `smiles`, with the products they expect: `Expectation`s for the option `attese` of the graph.
/// A rule with no structure condition is not listed (the core decides it by the formula alone); a rule that reads a structure but has no product to
/// compute (`remote_fixed_charge`) is not listed either.
pub fn attese(smiles: &str, t: &Table) -> Result<Vec<Expectation>> {
    Ok(expected_mol(&Mol::parse(smiles)?, t))
}

/// `attese` of a structure already read (the decoys of `mzlab-cli msn rules` are built as graphs).
pub fn expected_mol(m: &Mol, t: &Table) -> Vec<Expectation> {
    let groups = m.groups_ext();
    let mut out = vec![];
    for r in t
        .rules
        .iter()
        .filter(|r| r.structure_law() && (r.tipo != Tipo::Cleavage || r.site.is_some()))
    {
        if !soddisfa(m, &groups, r) {
            continue;
        }
        let products = match r.site.as_deref().and_then(|s| m.site(s)) {
            Some(p) => p,
            None => vec![(None, false)],
        };
        for (f, ione) in products {
            let produce = f.is_some() || r.site.as_deref().is_none_or(|s| !product_of_site(s));
            if produce {
                out.push(Expectation {
                    rule: r.id.clone(),
                    formula: f.unwrap_or_else(|| r.formula.clone()),
                    ione: ione || r.tipo == Tipo::Ion,
                });
            }
        }
    }
    out
}

/// The sites whose products are computed from the structure (a site of these with no product gives nothing, not the formula of the table).
fn product_of_site(s: &str) -> bool {
    matches!(
        s,
        "gamma_h_carbonyl" | "cyclohexene_ring" | "benzyl" | "alpha_c_n" | "acyl"
    )
}

fn soddisfa(m: &Mol, groups: &[&str], r: &Rule) -> bool {
    let ha = |g: &String| groups.contains(&g.as_str());
    r.all_groups.iter().all(ha)
        && (r.any_groups.is_empty() || r.any_groups.iter().any(ha))
        && !r.excludes.iter().any(ha)
        && r.site
            .as_deref()
            .is_none_or(|s| m.site(s).is_some_and(|p| !p.is_empty()))
}

/// Every group and site name that the table uses must be one this module knows (the test of the table).
pub fn unknown_names(t: &Table) -> Vec<String> {
    let mut v = vec![];
    for r in &t.rules {
        for g in r.all_groups.iter().chain(&r.any_groups).chain(&r.excludes) {
            let known = NEW_GROUPS.contains(&g.as_str()) || BASE_GROUPS.contains(&g.as_str());
            if !known {
                v.push(format!("{}:{g}", r.id));
            }
        }
        if let Some(s) = &r.site
            && !SITES.contains(&s.as_str())
        {
            v.push(format!("{}:{s}", r.id));
        }
    }
    v
}

/// The names of `Mol::groups()` (listed in `docs/agenti/mzfeat-tp.md`).
pub const BASE_GROUPS: [&str; 32] = [
    "halogen",
    "fluoro",
    "chloro",
    "chloro_beta_h",
    "bromo",
    "iodo",
    "aromatic_ring",
    "carboxylic_acid",
    "ester",
    "amide",
    "aldehyde",
    "ketone",
    "alpha_ch_hetero",
    "nitro",
    "amine_primary",
    "amine_secondary",
    "amine_tertiary",
    "amine_aromatic",
    "n_alkyl",
    "n_methyl",
    "n_isopropyl",
    "n_tbutyl",
    "sulfonamide",
    "heteroaromatic",
    "phenol",
    "alcohol",
    "ether",
    "o_alkyl",
    "sulfonyl",
    "sulfoxide",
    "sulfide",
    "ring_hetero_saturated",
];

/// `o` with the expectations of its structure (`o.smiles`) when the rules are on; the options of a graph without rules or without a SMILES (or with one
/// that does not parse: the page and the command report that where they read it) come back unchanged.
pub fn with_expected(o: &Options) -> Options {
    let mut o = o.clone();
    if o.regole.is_some()
        && let Some(Ok(a)) = o.smiles.as_deref().map(|s| attese(s, tabella_regole()))
    {
        o.attese = a;
    }
    o
}

/// How one candidate structure relates to a direct loss rule. Never a site assignment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LossSupport {
    /// No structural predicate (e.g. dissociation of an ammonium adduct).
    NoPredicate,
    /// Missing structure or a different precursor composition.
    Unchecked,
    Compatible,
    Incompatible,
}

/// Preserve the competing rules and their citations even when a candidate fails a
/// predicate. Only check the neutral structure of the ion that actually fragmented.
pub fn check_loss<'a>(
    t: &'a Table,
    ion: &DirectFragment<'_>,
    candidate: Option<&Mol>,
) -> Vec<(&'a Rule, LossSupport)> {
    let hints = t.loss_hints(ion);
    if hints.is_empty() {
        return Vec::new();
    }
    let expected = candidate
        .filter(|m| matches_precursor(m, ion))
        .map(|m| expected_mol(m, t));
    hints
        .into_iter()
        .map(|r| (r, support(r, expected.as_deref())))
        .collect()
}

fn support(rule: &Rule, expected: Option<&[Expectation]>) -> LossSupport {
    match expected {
        _ if !rule.structure_law() => LossSupport::NoPredicate,
        None => LossSupport::Unchecked,
        Some(rows)
            if rows
                .iter()
                .any(|a| !a.ione && a.rule == rule.id && a.formula == rule.formula) =>
        {
            LossSupport::Compatible
        }
        Some(_) => LossSupport::Incompatible,
    }
}

/// One dependent loss and the competing first steps that can precede it.
/// Support describes only the original precursor, never the intermediate ion.
pub struct LinkedLoss<'a> {
    pub dependent: &'a Rule,
    pub first_steps: Vec<(&'a Rule, LossSupport)>,
}

/// For independently linked MS2 and MS3 scans. A conflicting first step stays
/// visible and cannot confer structural support on the dependent loss.
pub fn check_linked_loss<'a>(
    t: &'a Table,
    first: &DirectFragment<'_>,
    next: &DirectFragment<'_>,
    candidate: Option<&Mol>,
) -> Vec<LinkedLoss<'a>> {
    let paths = t.sequential_loss_hints(first, next);
    if paths.is_empty() {
        return Vec::new();
    }
    let expected = candidate
        .filter(|m| matches_precursor(m, first))
        .map(|m| expected_mol(m, t));
    paths
        .into_iter()
        .map(|(dependent, sources)| LinkedLoss {
            dependent,
            first_steps: sources
                .into_iter()
                .map(|r| (r, support(r, expected.as_deref())))
                .collect(),
        })
        .collect()
}

fn matches_precursor(m: &Mol, ion: &DirectFragment<'_>) -> bool {
    use mzlab_core::elements::{fmt, parse_formula};
    if m.atoms.iter().map(|a| i64::from(a.charge)).sum::<i64>() != 0 {
        return false;
    }
    let Ok((counts, _)) = mzlab_core::ionpattern::ion_counts(&fmt(&m.formula()), ion.adduct) else {
        return false;
    };
    let Ok(observed) = parse_formula(ion.precursor) else {
        return false;
    };
    let predicted = counts
        .into_iter()
        .filter(|(_, n)| *n > 0)
        .map(|(e, n)| (e, n as u64))
        .collect();
    fmt(&observed) == fmt(&predicted)
}
