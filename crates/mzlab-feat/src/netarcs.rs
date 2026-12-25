//! The arcs of a network of mass differences, read by the products network (`rete`): for every rule whose change of
//! formula takes the formula of one ion to the formula of another, one arc per pair of ions, directed by the kinetics and then from the parent.

use std::collections::BTreeMap;

use mzlab_core::elements::{fmt, mass, parse_formula};

use crate::hypo::{Counts, Rules};

/// Sampling step of the kinetics (min): a source may peak this much after its product and still be consistent.
pub const STEP: f64 = 5.0;

/// The change from `a` to `b` as `+O`, `−2H`, `+O−2H`, `−CH2`: the label of the products table (`product_names::change_label`), so an arc and a product read the same.
pub fn delta_label(a: &Counts, b: &Counts) -> String {
    let mut d: Counts = b.clone();
    for (e, n) in a {
        *d.entry(e.clone()).or_default() -= n;
    }
    d.retain(|_, n| *n != 0);
    crate::product_names::change_label(&d)
}

/// The best arc of a pair of ions: `from` and `to` are indexes into the formulas (0 = the parent), `rule` into `Rules::rules`.
#[derive(Debug, Clone, PartialEq)]
pub struct Pair {
    pub from: usize,
    pub to: usize,
    pub rule: usize,
    /// `consistent`, `against` or `n/a`: whether the source peaks no later than the product.
    pub kinetic: &'static str,
}

pub fn counts(f: &str) -> Counts {
    let mut c = Counts::new();
    for (e, n) in parse_formula(f).unwrap_or_default() {
        *c.entry(e).or_insert(0) += n as i64;
    }
    c
}

/// The neutral formula of the parent from its ion: the ion changed as the first product goes from its ion to its neutral, so the adduct is the one of the run.
/// `products` = (neutral formula, ion formula); empty when no product has both.
pub fn parent_neutral<'a>(
    ion: &str,
    mut products: impl Iterator<Item = (&'a str, &'a str)>,
) -> String {
    let Some((neutral, own)) = products.find(|(n, i)| !n.is_empty() && !i.is_empty()) else {
        return String::new();
    };
    let mut c = counts(ion);
    for (e, n) in counts(neutral) {
        *c.entry(e).or_insert(0) += n;
    }
    for (e, n) in counts(own) {
        *c.entry(e).or_insert(0) -= n;
    }
    c.retain(|_, n| *n > 0);
    let f: Vec<(String, u64)> = c.into_iter().map(|(e, n)| (e, n as u64)).collect();
    fmt(&f)
}

/// Whether `b` is `a` plus `delta`, element by element.
pub fn same_change(a: &Counts, b: &Counts, delta: &Counts) -> bool {
    a.keys().chain(b.keys()).chain(delta.keys()).all(|e| {
        let g = |c: &Counts| c.get(e).copied().unwrap_or(0);
        g(b) - g(a) == g(delta)
    })
}

pub fn neutral_mass(c: &Counts) -> f64 {
    mass(
        &c.iter()
            .map(|(e, n)| (e.clone(), *n as u64))
            .collect::<Vec<_>>(),
    )
}

/// Best arc of every pair of ions (kinetics, then from the parent) over all the rules. Node 0 is the parent and never a target.
pub fn best_pairs(forms: &[Counts], tmax: &[Option<f64>], rules: &Rules) -> Vec<Pair> {
    let mut best: BTreeMap<(usize, usize), ((u8, u8), Pair)> = BTreeMap::new();
    for a in 0..forms.len() {
        for (ri, r) in rules.rules.iter().enumerate() {
            for b in
                (1..forms.len()).filter(|&b| b != a && same_change(&forms[a], &forms[b], &r.delta))
            {
                let kinetic = match (tmax[a], tmax[b]) {
                    (Some(ta), Some(tb)) if ta <= tb + STEP => "consistent",
                    (Some(_), Some(_)) => "against",
                    _ => "n/a",
                };
                let rank = (
                    match kinetic {
                        "consistent" => 2,
                        "n/a" => 1,
                        _ => 0,
                    },
                    u8::from(a == 0),
                );
                let key = (a.min(b), a.max(b));
                if best.get(&key).is_none_or(|e| rank > e.0) {
                    let pair = Pair {
                        from: a,
                        to: b,
                        rule: ri,
                        kinetic,
                    };
                    best.insert(key, (rank, pair));
                }
            }
        }
    }
    best.into_values().map(|e| e.1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The parent is read back in the adduct of the products, and the change to a product is the one of the neutral formulas.
    #[test]
    fn the_neutral_parent_follows_the_adduct_of_the_products() {
        let of = |ion, n, i| parent_neutral(ion, [("", ""), (n, i)].into_iter());
        assert_eq!(of("C12H16NO4", "C12H15NO5", "C12H16NO5"), "C12H15NO4");
        assert_eq!(of("C12H14NO4", "C12H15NO5", "C12H14NO5"), "C12H15NO4");
        assert_eq!(of("C12H15NNaO4", "C12H15NO5", "C12H15NNaO5"), "C12H15NO4");
        assert_eq!(parent_neutral("C12H14NO4", [].into_iter()), "");
    }
}
