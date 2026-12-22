//! When two library records are one compound: the same first InChIKey block, or the same name once the adduct some sources append is gone. Used by the match of
//! a spectrum (`matchres`), the Flow (`flowmatch`) and the `.wasm` of the libraries. Twins: `flow_level/names.rs` of `mzlab-feat`, `nameKey` of `livelli.js`
//! and `libreria-worker.js`; `tests/compound_names.json` runs the same names through all of them.

use crate::spec::Meta;

/// Names of adduct parts that are not formulas.
const PARTS: [&str; 8] = ["FA", "HAc", "Hac", "Ac", "ACN", "MeOH", "DMSO", "TFA"];
/// Elements an adduct is written with, the two-letter ones first.
const ELEMENTS: [&str; 20] = [
    "Na", "Cl", "Br", "Li", "Si", "Ca", "Mg", "Fe", "Zn", "Cs", "Ag", "C", "H", "N", "O", "S", "P",
    "F", "I", "K",
];

fn digits(s: &str) -> &str {
    s.trim_start_matches(|c: char| c.is_ascii_digit())
}

/// The rest of the word after one part («H», «2H2O», «ACN»), `None` when it does not start with one.
fn part(s: &str) -> Option<&str> {
    let s = digits(s);
    let ends = |r: &&str| r.is_empty() || r.starts_with(['+', '-', ']']);
    if let Some(r) = PARTS.iter().find_map(|p| s.strip_prefix(p).filter(ends)) {
        return Some(r);
    }
    let mut rest = s;
    while let Some(r) = ELEMENTS.iter().find_map(|e| rest.strip_prefix(e)) {
        rest = digits(r);
    }
    (rest.len() < s.len()).then_some(rest)
}

/// Whether a word is an adduct («[M+H]+», «M+Na», «[2M-H]-») and not the end of a name («m-toluate», «M-CRESOL»).
pub fn is_adduct_word(word: &str) -> bool {
    if let Some(t) = word.strip_prefix('[') {
        return digits(t)
            .strip_prefix(['M', 'm'])
            .is_some_and(|r| r.starts_with(['+', '-', ']']));
    }
    let Some(mut rest) = digits(word)
        .strip_prefix('M')
        .filter(|r| r.starts_with(['+', '-']))
    else {
        return false;
    };
    let mut parts = 0;
    while let Some(r) = rest.strip_prefix(['+', '-']).and_then(part) {
        (rest, parts) = (r, parts + 1);
    }
    let tail = digits(rest.strip_prefix(']').unwrap_or(rest));
    (parts > 0 || rest.len() == 1) && tail.chars().all(|c| matches!(c, '+' | '-' | '*'))
}

/// The name without the appended adduct, case and punctuation; empty for a record with no real name («unknown…», «NA», «null»).
pub fn name_key(name: &str) -> String {
    let mut w: Vec<&str> = name.split_whitespace().collect();
    if w.len() > 1 && w.last().is_some_and(|t| is_adduct_word(t)) {
        w.pop();
    }
    let mut n = w.concat().to_lowercase();
    n.retain(char::is_alphanumeric);
    if n.starts_with("unknown") || n == "na" || n == "null" {
        n.clear();
    }
    n
}

/// First block of an InChIKey, upper case; empty when the record has none.
pub fn key_block(inchikey: &str) -> String {
    inchikey.chars().take(14).collect::<String>().to_uppercase()
}

/// What tells a compound: `(key block, name key)`.
pub type Id = (String, String);

pub fn id_of(m: &Meta) -> Id {
    (key_block(&m.inchikey), name_key(&m.name))
}

/// One compound: the same key block, or the same name (libraries disagree on keys and spelling).
pub fn same(a: &Id, b: &Id) -> bool {
    (!a.0.is_empty() && a.0 == b.0) || (!a.1.is_empty() && a.1 == b.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shared_names_give_the_same_answer_as_the_other_copies() {
        let text = include_str!("../../../tests/compound_names.json");
        let v: serde_json::Value = serde_json::from_str(text).unwrap();
        for c in v["cases"].as_array().unwrap() {
            let s = |k: &str| name_key(c[k].as_str().unwrap());
            let same = !s("a").is_empty() && s("a") == s("b");
            assert_eq!(same, c["same"], "{} / {}", c["a"], c["b"]);
        }
    }
}
