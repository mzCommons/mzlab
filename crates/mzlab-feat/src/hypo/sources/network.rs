//! The reaction network: the walk over the rules in which a step can use what the steps before it made. A state is the multiset of rules used so far; the
//! functional groups it has are those of the parent plus what those rules `creates`, so a rule whose `groups` conditions the parent does not meet fires once
//! an earlier step has made them (an oxidation to an aldehyde, then its oxidation to the acid, then the loss of the acid group). Groups only accumulate, so a
//! state is the same whatever the order of its rules, and the walk keeps one per multiset: with no rule that creates anything it is the flat table of
//! `from_rules_log`, label for label.

use std::collections::BTreeSet;

use super::{path_of, Path};
use crate::hypo::rules::{Counts, Rule, Rules};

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
