//! Candidate identity for margins and rivals. Keep the page twin in livelli.js in sync.
use super::Cand;
use crate::sortc::SortC;
use mzlab_core::compound_name::{is_adduct_word, name_key};

fn lipid(name: &str) -> Option<String> {
    if !name.contains(':') {
        return None;
    }
    let mut words: Vec<_> = name.split_whitespace().collect();
    if words.last().is_some_and(|w| is_adduct_word(w)) {
        words.pop();
    }
    let text = words.join(" ").to_ascii_uppercase();
    let (class, tail) = text.split_at(text.find([' ', '('])?);
    if !matches!(
        class,
        "FA" | "CAR"
            | "CE"
            | "NAE"
            | "LPC"
            | "LPE"
            | "LPA"
            | "LPG"
            | "LPI"
            | "LPS"
            | "MG"
            | "PC"
            | "PE"
            | "PA"
            | "PG"
            | "PI"
            | "PS"
            | "DG"
            | "BMP"
            | "TG"
            | "LCL"
            | "CL"
            | "SPB"
            | "CER"
            | "CERP"
            | "HEXCER"
            | "HEX2CER"
            | "HEX3CER"
            | "SHEXCER"
            | "SM"
    ) {
        return None;
    }
    let tail = tail.replace(' ', "");
    let tail = tail
        .strip_prefix('(')
        .and_then(|t| t.strip_suffix(')'))
        .unwrap_or(&tail);
    let (carbon, unsaturation) = tail.split_once(':')?;
    let carbon = ["O-", "P-", "D", "T", "M"]
        .iter()
        .find_map(|prefix| carbon.strip_prefix(prefix))
        .unwrap_or(carbon);
    if carbon.is_empty()
        || !carbon.bytes().all(|b| b.is_ascii_digit())
        || !unsaturation.starts_with(|c: char| c.is_ascii_digit())
    {
        return None;
    }
    // Only underscore chains are unordered. Preserve sn order and all position/geometry marks.
    let mut chains: Vec<_> = tail.split('_').collect();
    if !tail.contains('/') {
        chains.sortc();
    }
    Some(format!("{class} {}", chains.join("_")))
}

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

#[test]
fn lipid_rivals_in_both_orders() {
    use super::{assess, rivals::rivals_of, Evidence};
    let cases: Vec<(String, String, String, String, bool)> =
        serde_json::from_str(include_str!("../../../../tests/lipid_rivals.json")).unwrap();
    for (a, b, x, y, equal) in cases {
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
                if equal { "2a" } else { "3a" }
            );
            e.cands.reverse();
        }
    }
}
