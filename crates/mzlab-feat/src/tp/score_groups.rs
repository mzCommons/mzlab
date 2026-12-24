//! The conjugation groups of the score (`tp::score`): what a cell or an organism adds whole to a product, and the counts arithmetic the comparison with the
//! parent needs. A conjugate brings elements the parent has not, so it is never found by a search within the elements of the parent alone.

use mzlab_core::elements::mass_of;

use super::Counts;

/// Groups a cell or an organism adds whole, with what they add to the product: a conjugate leaves the elements of the parent, so the rest of its formula is
/// searched at the mass without the group and the group is put back. One group per formula; the name is written on the candidate.
pub(super) const GROUPS: [(&str, &str); 9] = [
    ("glucuronide", "C6H8O6"),
    ("sulfate", "SO3"),
    ("acetyl", "C2H2O"),
    ("methyl", "CH2"),
    ("glycine", "C2H3NO"),
    ("glutathione", "C10H15N3O6S"),
    ("cysteinylglycine", "C5H8N2O3S"),
    ("cysteine", "C3H5NO2S"),
    ("mercapturic acid", "C5H7NO3S"),
];
/// The lightest rest of a formula worth searching under a group: a share of the parent and never less than `REST_DA`. A cell conjugates a molecule, not a
/// small piece of one, so a rest much lighter than the parent is not worth the search.
pub(super) const REST_SHARE: f64 = 0.5;
pub(super) const REST_DA: f64 = 40.0;

/// The counts of `a` with those of `b` added.
pub(super) fn plus(a: &Counts, b: &Counts) -> Counts {
    let mut out = a.clone();
    for (e, n) in b {
        match out.iter_mut().find(|x| &x.0 == e) {
            Some(x) => x.1 += n,
            None => out.push((e.clone(), *n)),
        }
    }
    out.retain(|x| x.1 != 0);
    crate::sortc::slice_by(&mut out, |a, b| a.0.cmp(&b.0));
    out
}

/// The counts of `a` with those of `b` taken away (never below zero).
pub(super) fn minus(a: &Counts, b: &Counts) -> Counts {
    let neg: Counts = b.iter().map(|(e, n)| (e.clone(), -n)).collect();
    plus(a, &neg).into_iter().filter(|x| x.1 > 0).collect()
}

/// The monoisotopic mass of counts, `None` when an element is not known.
pub(super) fn mass_of_counts(c: &Counts) -> Option<f64> {
    c.iter()
        .map(|(e, n)| mass_of(e).map(|m| m * *n as f64))
        .sum()
}
