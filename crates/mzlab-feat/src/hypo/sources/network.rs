//! The reaction network: the walk over the rules in which a step can use what the steps before it made. A state is the multiset of rules used so far; the
//! functional groups it has are those of the parent plus what those rules `creates`, so a rule whose `groups` conditions the parent does not meet fires once
//! an earlier step has made them (an oxidation to an aldehyde, then its oxidation to the acid, then the loss of the acid group). Groups only accumulate, so a
//! state is the same whatever the order of its rules, and the walk keeps one per multiset: with no rule that creates anything it is the flat table of
//! `from_rules_log`, label for label. `generations` is the loop over the generations of both the flat table and the network.

use std::collections::{BTreeMap, BTreeSet};

use super::{cap_generation, combos, path_of, GenCount, Path};
use crate::hypo::rules::{Counts, Rule, Rules};
use crate::hypo::HypoParams;

pub(super) struct Walk<'a> {
    rules: &'a Rules,
    all: Vec<&'a Rule>,
    parent: &'a Counts,
    base: BTreeSet<&'a str>,
    /// The multisets of the last generation, rule indices in ascending order.
    states: BTreeSet<Vec<usize>>,
    /// The rules some state could take: the ones the log of the generations lists.
    pub used: BTreeSet<usize>,
}

impl<'a> Walk<'a> {
    pub fn new(rules: &'a Rules, parent: &'a Counts, groups: &'a [String]) -> Walk<'a> {
        Walk {
            rules,
            all: rules.rules.iter().collect(),
            parent,
            base: groups.iter().map(String::as_str).collect(),
            states: BTreeSet::from([Vec::new()]),
            used: BTreeSet::new(),
        }
    }

    /// The groups of a state, sorted: those of the parent and what its rules create.
    fn groups_of(&self, state: &[usize]) -> Vec<String> {
        let mut g = self.base.clone();
        for &i in state {
            g.extend(self.all[i].creates.iter().map(String::as_str));
        }
        g.into_iter().map(String::from).collect()
    }

    /// One more generation: every state of the last one taken by every rule that its groups allow. Gives each new state's net change of formula and path to
    /// `add`, in the ascending order of the rule indices (the order of the flat table).
    pub fn step(&mut self, add: &mut dyn FnMut(Counts, Path)) {
        let mut next: BTreeSet<Vec<usize>> = BTreeSet::new();
        for s in &self.states {
            let groups = self.groups_of(s);
            for (i, r) in self.all.iter().enumerate() {
                if !self.rules.applies(r, self.parent, Some(&groups)) {
                    continue;
                }
                self.used.insert(i);
                let at = s.partition_point(|&x| x <= i);
                let mut m = s.clone();
                m.insert(at, i);
                if m.iter().filter(|&&x| x == i).count() <= usize::from(r.max_steps) {
                    next.insert(m);
                }
            }
        }
        for m in &next {
            let order = self.order(m);
            if let Some((net, path)) = path_of(&self.all, &order)
                && !net.is_empty()
            {
                add(net, path);
            }
        }
        self.states = next;
    }

    /// An order in which the rules of a state can run, the lowest index first when it can (the order of the label).
    fn order(&self, state: &[usize]) -> Vec<usize> {
        let mut left = state.to_vec();
        let mut groups: BTreeSet<&str> = self.base.clone();
        let mut out = Vec::with_capacity(state.len());
        while !left.is_empty() {
            let have: Vec<String> = groups.iter().map(|g| (*g).to_string()).collect();
            // groups only accumulate, so one of the rules left can always run
            let at = left
                .iter()
                .position(|&i| self.rules.applies(self.all[i], self.parent, Some(&have)))
                .unwrap_or(0);
            let i = left.remove(at);
            groups.extend(self.all[i].creates.iter().map(String::as_str));
            out.push(i);
        }
        out
    }
}

/// The net formulas of each generation, at most `max_steps` chained reactions, over the rules the parent can use (`ok`) or the network `walk`; the formulas of
/// all generations with their first path, and the count of each generation.
pub(super) fn generations(
    ok: &[&Rule],
    mut walk: Option<&mut Walk>,
    p: &HypoParams,
) -> (BTreeMap<Counts, Path>, Vec<GenCount>) {
    let mut best: BTreeMap<Counts, Path> = BTreeMap::new();
    let mut seen: BTreeSet<Counts> = BTreeSet::new();
    let mut counts = Vec::new();
    for k in 1..=(p.max_steps as usize).min(4) {
        let mut fresh: BTreeMap<Counts, Path> = BTreeMap::new();
        let mut add = |net: Counts, path: Path| match fresh.get_mut(&net) {
            None if !seen.contains(&net) => {
                fresh.insert(net, path);
            }
            Some(b) if path.label != b.label && !b.alts.contains(&path.label) => {
                b.alts.push(path.label)
            }
            _ => {}
        };
        if let Some(w) = walk.as_deref_mut() {
            w.step(&mut add);
        } else {
            combos(ok.len(), k, 0, &mut Vec::new(), &mut |c| {
                if let Some((net, path)) = path_of(ok, c) {
                    if !net.is_empty() {
                        add(net, path);
                    }
                }
            });
        }
        let formed = fresh.len() as u32;
        seen.extend(fresh.keys().cloned());
        let (fresh, cut) = cap_generation(fresh, p.max_per_generation);
        best.extend(fresh);
        counts.push(GenCount {
            generation: k as u8,
            formed,
            cut,
        });
    }
    (best, counts)
}
