//! The first block of an InChIKey (14 letters, the molecular skeleton) from an InChI text: SHA-256 of the main layers, then the
//! InChI base-26 code. MSnLib and GNPS records give an InChI (or a SMILES made into one earlier) but no key, and grouping by key needs it.
//! Checked against keys made by the InChI library itself on 40 000 molecules (charges, salts, isotopes, stereo): same 14 letters.

use crate::sha256::sha256;

/// The InChIKey of the empty InChI, which some sources write for a structure they do not know.
pub fn is_empty_key(key: &str) -> bool {
    key.get(..14)
        .is_some_and(|b| b.eq_ignore_ascii_case("MOSFIJXAXDLOML"))
}

/// 14 bits make three letters: 26³ = 17 576 triples, of which 16 384 are used. The triples `E**` and `TA*`..`TTV` are never produced.
fn triple(x: u32, out: &mut String) {
    let v = x + if x >= 2704 { 676 } else { 0 } + if x >= 12168 { 516 } else { 0 };
    for d in [v / 676, v / 26 % 26, v % 26] {
        out.push(char::from(b'A' + (d % 26) as u8));
    }
}

/// A formula starts with an element, or with the count of a repeated component («2H2O»); anything else is not a formula layer.
fn starts_like_formula(f: &str) -> bool {
    let rest = f.trim_start_matches(|c: char| c.is_ascii_digit());
    rest.starts_with(|c: char| c.is_ascii_uppercase())
}

/// The skeleton block of the key of `inchi` (`InChI=1S/...` or `InChI=1/...`); `None` when the text is not an InChI.
/// GNPS records also have it between quotes, and some without `InChI=`.
/// Only the formula, `/c`, `/h` and `/q` layers go into the first block: charge by protons, stereo and isotopes belong to the second.
pub fn skeleton_from_inchi(inchi: &str) -> Option<String> {
    let t = inchi.trim().trim_matches('"').trim();
    let t = t.strip_prefix("InChI=").unwrap_or(t);
    let mut parts = t.split('/');
    let version = parts.next()?;
    if !matches!(version, "1S" | "1") {
        return None;
    }
    let formula = parts.next().filter(|f| starts_like_formula(f))?;
    let mut main = String::from(formula);
    for p in parts {
        if !p.starts_with(['c', 'h', 'q']) {
            break;
        }
        main.push('/');
        main.push_str(p);
    }
    let d = sha256(&[main.as_bytes()]);
    // the first 65 bits, least significant byte first: four 14-bit groups, then 9 bits
    let mut bits: u128 = 0;
    for (i, b) in d.iter().take(9).enumerate() {
        bits |= u128::from(*b) << (8 * i);
    }
    let mut key = String::with_capacity(14);
    for j in 0..4 {
        triple(((bits >> (14 * j)) & 0x3fff) as u32, &mut key);
    }
    let last = ((bits >> 56) & 0x1ff) as u32;
    for d in [last / 26, last % 26] {
        key.push(char::from(b'A' + (d % 26) as u8));
    }
    Some(key)
}

#[cfg(test)]
#[path = "inchikey_tests.rs"]
mod tests;
