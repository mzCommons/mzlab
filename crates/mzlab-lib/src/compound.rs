//! Outside lipid shorthand, two library records are one compound by the same first InChIKey block, or the same name once the adduct some sources append is gone. Used by the match of
//! a spectrum (`matchres`), the Flow (`flowmatch`) and the `.wasm` of the libraries. The key of a name is `compound_name` of
//! `mzlab-core`. Twins: `nameKey` of `livelli.js` and `libreria-worker.js`; `tests/compound_names.json` runs the same names through all of them.

use crate::spec::Meta;
pub use mzlab_core::compound_name::{is_adduct_word, name_key};

/// First block of an InChIKey, upper case; empty when the record has none.
pub fn key_block(inchikey: &str) -> String {
    inchikey.chars().take(14).collect::<String>().to_uppercase()
}

/// The first field stays the display connectivity block. The second is a comparison key.
/// A colon cannot occur in a generic name_key. Lipids retain their shorthand and full key.
pub type Id = (String, String);

pub fn id_of(m: &Meta) -> Id {
    let name = match mzlab_core::compound_name::lipid(&m.name) {
        Some(label) => format!("lipid:{label}:{}", m.inchikey.to_ascii_uppercase()),
        None => name_key(&m.name),
    };
    (key_block(&m.inchikey), name)
}

/// Connectivity alone cannot identify a lipid or bridge conflicting full keys.
pub fn lipid_pair(a: &Id, b: &Id) -> bool {
    a.1.starts_with("lipid:") || b.1.starts_with("lipid:")
}

/// Other compounds can agree by key block or name.
pub fn same(a: &Id, b: &Id) -> bool {
    if lipid_pair(a, b) {
        return a.1 == b.1;
    }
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
