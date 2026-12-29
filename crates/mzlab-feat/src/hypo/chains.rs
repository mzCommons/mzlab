//! A polymer as the parent of the products search: the repeat unit, the range of `n`, the end groups and the molecule a chain may lose give a list of short
//! chains (the oligomers of `screen.suspects`), and the rules of the profile are applied to each one. A chain is a hypothesis itself (source `imported`, label
//! `Name n=4 (H, OH)`), and a product is `Name n=4 (H, OH) > hydroxylation`: the label says the chain, its ends and the reaction. The polymer is a solid, so no
//! signal of it is asked for. Formulas only: the groups of a chain are not read, so the rules that need a group do not apply.

use std::collections::BTreeMap;

use mzlab_core::elements;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::Value;

use super::filter::FilterLog;
use super::rules::Rules;
use super::sources::{self, GenCount, GenLog};
use super::{counts_of, filter, merge, HypoParams, Hypothesis, Outcome, Registry};
use crate::flow_screen_suspects::polymer::Row;

/// Most reaction products kept for all the chains together; each chain keeps its share, the fewest reactions first.
pub const MOST: usize = 5_000;

/// What the parent file says of the polymer (`{"polymer": {...}}`): the same cells as a row of a suspect CSV.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PolymerSpec {
    pub name: String,
    /// Repeat unit with two open ends (`*CC(Cl)*`), or `unit`, its formula.
    pub smiles: String,
    pub unit: String,
    /// One length or a range (`3-8`).
    pub n: String,
    /// `H/OH; H/acid`; empty: the pairs of the common ends of a cut chain.
    pub ends: String,
    /// A molecule the chain may lose (`HCl`, `HCl:5`).
    pub loss: String,
}

impl PolymerSpec {
    /// The member `polymer` of a parent file, `None` when it has none or not a repeat unit and a length.
    pub fn read(v: &Value) -> Option<PolymerSpec> {
        let p = v.get("polymer")?;
        let s = |k: &str| {
            p.get(k)
                .and_then(Value::str)
                .unwrap_or("")
                .trim()
                .to_string()
        };
        let spec = PolymerSpec {
            name: s("name"),
            smiles: s("smiles"),
            unit: s("unit"),
            n: s("n"),
            ends: s("ends"),
            loss: s("loss"),
        };
        (!(spec.smiles.is_empty() && spec.unit.is_empty()) && !spec.n.is_empty()).then_some(spec)
    }

    /// The chains, by their label.
    pub fn chains(&self) -> Result<Vec<Chain>> {
        let row = Row {
            name: &self.name,
            smiles: &self.smiles,
            unit: &self.unit,
            n: &self.n,
            ends: &self.ends,
            loss: &self.loss,
        };
        let bad = |what: &str| Error::new("err.tp.polymer").with("value", what);
        let over = |count: usize| {
            Error::new("err.tp.polymerLimit")
                .with("count", count)
                .with("max", crate::flow_screen_suspects::polymer::MOST)
        };
        let mut out: Vec<Chain> = row
            .entries_by(&bad, &over)?
            .into_iter()
            .map(|e| Chain {
                label: e.name,
                formula: e.formula,
            })
            .collect();
        crate::sortc::any_by(&mut out, |a, b| a.label.cmp(&b.label));
        Ok(out)
    }
}

/// A short chain: its label (`Name n=4 (H, OH)`) and neutral formula.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chain {
    pub label: String,
    pub formula: String,
}

/// The hypotheses of all the chains: each chain, and each product of the rules of `rules` from it. The formula filter, when `p` asks for it, runs per chain
/// with the M+2/M of its own formula, so a chain with Cl keeps the pattern its length gives, and one that lost HCl keeps the one of the Cl it has left.
pub fn generate(rules: &Rules, chains: &[Chain], p: &HypoParams) -> Result<Registry> {
    let share = (MOST / chains.len().max(1)).max(1);
    let mut raw: Vec<Hypothesis> = Vec::new();
    let mut log: Option<GenLog> = None;
    let mut filtered: Option<FilterLog> = None;
    let (mut cut, mut impossible) = (0u32, 0u32);
    let own = HypoParams {
        m2_ref: None,
        m2_obs: None,
        ..p.clone()
    };
    for c in chains {
        let f = elements::parse_formula(&c.formula)?;
        let pc = counts_of(&f);
        let (mut made, gens) = sources::from_rules_log(rules, &pc, None, &own);
        impossible += gens.impossible;
        if own.formula_filter {
            let (kept, l) = filter::apply(made, rules, &pc, None, &own);
            made = kept;
            filtered = Some(add_filter(filtered, l));
        }
        for h in &mut made {
            h.label = format!("{} > {}", c.label, h.label);
            for a in &mut h.alternatives {
                *a = a.replacen(" (", &format!(" ({} > ", c.label), 1);
            }
        }
        crate::sortc::any_by(&mut made, |a, b| {
            (a.steps.cmp(&b.steps))
                .then_with(|| a.level.cmp(&b.level))
                .then_with(|| a.label.cmp(&b.label))
        });
        if made.len() > share {
            cut += (made.len() - share) as u32;
            made.truncate(share);
        }
        raw.extend(made);
        raw.push(sources::chain_hypothesis(&f, p, &c.label));
        log = Some(add_log(log, gens));
    }
    let mut log = log.unwrap_or_else(|| empty_log(rules, p));
    log.chains = chains.len() as u32;
    log.chains_cut = cut;
    let hyps = merge(raw, p.nominal);
    let outcomes = vec![Outcome::NotSearched; hyps.len()];
    Ok(Registry {
        hyps,
        outcomes,
        rules_version: rules.version,
        polarity: p.polarity,
        suspects_cut: 0,
        impossible,
        filter: filtered,
        generations: Some(log),
    })
}

fn empty_log(rules: &Rules, p: &HypoParams) -> GenLog {
    GenLog {
        profile: rules.profile.clone(),
        rules: Vec::new(),
        skipped: 0,
        cap: p.max_per_generation as u32,
        network: false,
        counts: Vec::new(),
        impossible: 0,
        chains: 0,
        chains_cut: 0,
    }
}

/// The log of the chains so far with one more: the rules that any chain could use, the counts of each generation added up.
fn add_log(so_far: Option<GenLog>, more: GenLog) -> GenLog {
    let Some(mut all) = so_far else { return more };
    for r in more.rules {
        if !all.rules.contains(&r) {
            all.rules.push(r);
        }
    }
    all.skipped = all.skipped.min(more.skipped);
    let mut by: BTreeMap<u8, (u32, u32)> = BTreeMap::new();
    for c in all.counts.iter().chain(&more.counts) {
        let e = by.entry(c.generation).or_default();
        e.0 += c.formed;
        e.1 += c.cut;
    }
    all.counts = by
        .into_iter()
        .map(|(generation, (formed, cut))| GenCount {
            generation,
            formed,
            cut,
        })
        .collect();
    all
}

/// The counts of the filter over all the chains; the reference ratio is the one of each chain's own formula (`chain_formula`), so none is written.
fn add_filter(so_far: Option<FilterLog>, l: FilterLog) -> FilterLog {
    let Some(mut all) = so_far else {
        return FilterLog {
            m2_ref: 0.0,
            m2_source: "chain_formula",
            m2_obs: None,
            ..l
        };
    };
    all.seen += l.seen;
    all.kept += l.kept;
    all.unreachable += l.unreachable;
    all.m2_off += l.m2_off;
    all.unchecked += l.unchecked;
    all.structural += l.structural;
    all
}
