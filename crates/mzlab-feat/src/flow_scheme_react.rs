//! The reactions of an arc of the transformation scheme (`flow_scheme`): the rules, one or two in a row, whose change of formula takes one formula to another,
//! and their names in words.

use crate::hypo::{Counts, Rule, Rules};
use crate::netarcs::same_change;
use crate::sortc::SortC;

/// The rules that explain a change.
pub(crate) struct Found {
    /// In words, the likeliest first.
    pub names: Vec<String>,
    /// Reactions in a row: 2 when only pairs of rules give the change.
    pub steps: u32,
    pub scope: &'static str,
}

pub(crate) struct Reactions<'a> {
    rules: &'a [Rule],
}

fn scope(level: u8) -> &'static str {
    match level {
        0..=2 => "literature",
        3 => "class",
        _ => "generic",
    }
}

/// `s_oxidation_sulfoxide` -> `S-oxidation sulfoxide`, `loss_of_c2h4` -> `loss of C2H4`.
pub(crate) fn words(id: &str) -> String {
    let parts: Vec<&str> = id.split('_').filter(|p| !p.is_empty()).collect();
    let mut out = String::new();
    let mut joined = true;
    for (i, p) in parts.iter().enumerate() {
        if !joined {
            out.push(' ');
        }
        joined = false;
        let atom = matches!(*p, "n" | "s" | "o") && i + 1 < parts.len();
        let formula = matches!(*p, "co" | "oh" | "h")
            || (p.bytes().any(|b| b.is_ascii_digit())
                && p.bytes()
                    .all(|b| b.is_ascii_digit() || b"chnos".contains(&b)));
        match *p {
            "kolbe" => out.push_str("Kolbe"),
            _ if atom => {
                out.push_str(&p.to_uppercase());
                out.push('-');
                joined = true;
            }
            _ if formula => out.push_str(&p.to_uppercase()),
            _ => out.push_str(p),
        }
    }
    out
}

impl<'a> Reactions<'a> {
    pub fn new(rules: &'a Rules) -> Self {
        Reactions {
            rules: &rules.rules,
        }
    }

    /// Can `from` undergo the rule, by its elements? The functional groups are not judged: the scheme reads formulas.
    fn possible(r: &Rule, from: &Counts) -> bool {
        let n = |e: &str| from.get(e).copied().unwrap_or(0);
        r.all.iter().all(|(e, k)| n(e) >= *k)
            && (r.any.is_empty() || r.any.iter().any(|e| n(e) > 0))
    }

    /// The reactions that take `from` to `to`; `first` (a rule id) goes before the others.
    pub fn of(&self, from: &Counts, to: &Counts, first: &str) -> Found {
        let usable: Vec<&Rule> = self
            .rules
            .iter()
            .filter(|r| Self::possible(r, from))
            .collect();
        let mut one: Vec<&Rule> = usable
            .iter()
            .copied()
            .filter(|r| same_change(from, to, &r.delta))
            .collect();
        one.sortc_by_key(|r| (r.id != first, r.level));
        let mut names: Vec<String> = Vec::new();
        let mut add = |n: String| {
            if !names.contains(&n) {
                names.push(n);
            }
        };
        if let Some(best) = one.first() {
            let scope = scope(best.level);
            one.iter().for_each(|r| add(words(&r.id)));
            return Found {
                names,
                steps: 1,
                scope,
            };
        }
        let mut two = Vec::new();
        for (i, a) in usable.iter().enumerate() {
            for b in &usable[i..] {
                let mut sum = a.delta.clone();
                for (e, n) in &b.delta {
                    *sum.entry(e.clone()).or_insert(0) += n;
                }
                if same_change(from, to, &sum) {
                    two.push((a.level.max(b.level), *a, *b));
                }
            }
        }
        two.sortc_by_key(|t| t.0);
        let best = two.first().map(|t| t.0);
        for (_, a, b) in &two {
            add(format!("{} + {}", words(&a.id), words(&b.id)));
        }
        Found {
            names,
            steps: if best.is_some() { 2 } else { 1 },
            scope: best.map_or("", scope),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::words;

    #[test]
    fn the_rules_read_as_words() {
        for (id, want) in [
            ("hydroxylation", "hydroxylation"),
            ("n_demethylation", "N-demethylation"),
            ("s_oxidation_sulfoxide", "S-oxidation sulfoxide"),
            ("loss_of_c2h4", "loss of C2H4"),
            ("ring_opening_minus_co", "ring opening minus CO"),
            (
                "loss_of_propene_n_deisopropylation",
                "loss of propene N-deisopropylation",
            ),
            ("denitration_oh", "denitration OH"),
            ("photo_kolbe_oxidised", "photo Kolbe oxidised"),
        ] {
            assert_eq!(words(id), want);
        }
    }
}
