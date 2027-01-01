//! Candidate identity for margins and rivals. Keep the page twin in livelli.js in sync.
use super::Cand;
use mzlab_core::compound_name::{lipid, name_key};

pub(crate) fn same(a: &Cand, b: &Cand) -> bool {
    match (lipid(&a.name), lipid(&b.name)) {
        (None, None) => {}
        // A missing key must not bridge two conflicting full keys in a group.
        (left, right) => return left == right && a.ik.eq_ignore_ascii_case(&b.ik),
    }
    let block = |c: &Cand| c.ik.chars().take(14).collect::<String>().to_uppercase();
    let x = block(a);
    if !x.is_empty() && x == block(b) {
        return true;
    }
    let n = name_key(&a.name);
    !n.is_empty() && n == name_key(&b.name)
}

/// L2a proposes a structure: the best compound, the first of `list` (any of its spectra), states one as a key, a SMILES or a lipid shorthand name (#10608).
pub(super) fn states_structure(list: &[Cand]) -> bool {
    let Some(best) = list.first() else {
        return false;
    };
    let stated = |c: &Cand| !c.ik.is_empty() || !c.smiles.is_empty();
    lipid(&best.name).is_some()
        || stated(best)
        || list.iter().skip(1).any(|c| stated(c) && same(best, c))
}

#[test]
fn lipid_rivals_in_both_orders() {
    use super::{assess, rivals::rivals_of, Evidence};
    let cases: Vec<(String, String, String, String, bool)> =
        serde_json::from_str(include_str!("../../../../tests/lipid_rivals.json")).unwrap();
    for (a, b, x, y, equal) in cases {
        // two entries with no key and no lipid name state no structure: one compound, but not 2a (#10608)
        let stated = !x.is_empty() || !y.is_empty() || lipid(&a).is_some();
        let hit = |name: String, key: String| Cand {
            name,
            ik: if key.is_empty() {
                key
            } else {
                format!("AAAAAAAAAAAAAA-{}-N", key.repeat(10))
            },
            ent: Some(0.98),
            cos: Some(0.93),
            shared: Some(8.),
            dprec: Some(2.),
            nlib: Some(30.),
            ..Cand::default()
        };
        let mut e = Evidence {
            cands: vec![hit(a, x), hit(b, y)],
            n_scans: 3.,
            ..Evidence::default()
        };
        for _ in 0..2 {
            assert_eq!(same(&e.cands[0], &e.cands[1]), equal);
            assert_eq!(
                rivals_of(&e, "mzlab", &[]).unwrap().len(),
                usize::from(!equal)
            );
            assert_eq!(
                assess(&e, "mzlab").unwrap().level,
                if equal && stated { "2a" } else { "3a" }
            );
            e.cands.reverse();
        }
    }
}
