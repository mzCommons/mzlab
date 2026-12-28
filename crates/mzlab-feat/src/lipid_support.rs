//! Chain and sn support for one already ranked group of lipid hypotheses.
//!
//! Pass **all** tied alternatives for one class and sum before display truncation.
//! The caller validates the shorthand and supplies canonical chain identifiers
//! and annotations from the same query. Names, scores and the absence of rivals
//! are never evidence. This module neither matches peaks nor changes ranking.
//!
//! Each peak has one stable query identifier across annotations. Reusing a peak
//! for different claims makes it ambiguous. Shared losses cannot support even
//! one chain. Every distinct chain needs direct evidence and every sn slot
//! needs independent localization. Conflicting annotations cap the result at
//! the last uncontested tier. Repeated chains need multiplicity evidence that
//! this contract cannot express, so they stay unresolved.
//!
//! Keep the reported names for provenance. Display only the common supported
//! tier, never the slash order of a name as a fallback. Unresolved means no
//! chain assignment here. Class and sum support are assessed separately.
//! This contract does not localize double bonds or infer stereochemistry.

use std::collections::{BTreeMap, BTreeSet};

/// An upstream hypothesis. The chain list is in sn order only when specified.
#[derive(Clone, Copy, Debug)]
pub struct Candidate<'a> {
    pub reported: &'a str,
    pub chains: &'a [&'a str],
    pub ordered: bool,
}

/// Interpretation of an observed query peak, independent of candidate rank.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Claim<'a> {
    SharedLoss,
    Chain(&'a str),
    /// Chain and one-based sn slot.
    Sn(&'a str, usize),
}

#[derive(Debug, Eq, PartialEq)]
pub enum Support<'a> {
    Unresolved,
    /// Canonical lexical order, with no implied position.
    Chains(Vec<&'a str>),
    /// One entry per sn slot in order.
    Sn(Vec<&'a str>),
}

#[derive(Debug, Eq, PartialEq)]
pub struct Assessment<'a> {
    pub reported: Vec<&'a str>,
    pub supported: Support<'a>,
}

/// Classify without selecting a winner. Each observation is (query peak ID, claim).
pub fn classify<'a>(
    group: &[Candidate<'a>],
    observations: &[(usize, Claim<'_>)],
) -> Assessment<'a> {
    Assessment {
        reported: group.iter().map(|c| c.reported).collect(),
        supported: common_support(group, observations),
    }
}

fn common_support<'a>(group: &[Candidate<'a>], observations: &[(usize, Claim<'_>)]) -> Support<'a> {
    let Some(first) = group.first() else {
        return Support::Unresolved;
    };
    let expected: BTreeSet<_> = first.chains.iter().copied().collect();
    if expected.is_empty()
        || expected.iter().any(|s| s.trim().is_empty())
        || group.iter().any(|c| {
            c.chains.len() != expected.len()
                || c.chains.iter().copied().collect::<BTreeSet<_>>() != expected
        })
    {
        return Support::Unresolved;
    }

    let mut peaks = BTreeMap::new();
    for &(id, claim) in observations {
        let previous = peaks.entry(id).or_insert(claim);
        if *previous != claim {
            *previous = Claim::SharedLoss;
        }
    }
    let mut chains = BTreeSet::new();
    let mut slots = BTreeSet::new();
    for claim in peaks.into_values() {
        match claim {
            Claim::SharedLoss => {}
            Claim::Chain(chain) => {
                chains.insert(chain);
            }
            Claim::Sn(chain, slot) => {
                slots.insert((slot, chain));
            }
        }
    }
    if chains != expected {
        return Support::Unresolved;
    }
    let unanimous = group.iter().all(|c| c.ordered && c.chains == first.chains);
    if unanimous
        && slots.len() == expected.len()
        && first
            .chains
            .iter()
            .enumerate()
            .all(|(i, chain)| slots.contains(&(i + 1, *chain)))
    {
        Support::Sn(first.chains.to_vec())
    } else {
        Support::Chains(expected.into_iter().collect())
    }
}
