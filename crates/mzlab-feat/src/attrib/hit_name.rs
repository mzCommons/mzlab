//! The name of a library hit as the compound is called: database prefixes, instrument suffixes, leading accessions and the collision-energy tag taken off.
//! GNPS2 and mzMine library hits share the format; the Attributio reader and the attribution table read the same function.

const DB_PREFIXES: [&str; 5] = [
    "Massbank:",
    "MassbankEU:",
    "MoNA:",
    "ReSpect:",
    "Spectral Match to ",
];
const INSTR_SUFFIXES: [&str; 4] = [" from NIST14", " - 30.0 eV", " - 40.0 eV", " - 20.0 eV"];

/// `^(?:[A-Z]{2,3}\d{5,}|\d{5,})\s+`: the leading accession of an entry (MassBank, ReSpect, a bare MoNA or GNPS number); the length to remove.
fn accession_len(s: &str) -> usize {
    let b = s.as_bytes();
    let letters = b.iter().take_while(|c| c.is_ascii_uppercase()).count();
    if letters == 1 || letters > 3 {
        return 0;
    }
    let digits = b[letters..]
        .iter()
        .take_while(|c| c.is_ascii_digit())
        .count();
    if digits < 5 {
        return 0;
    }
    let at = letters + digits;
    let ws = s[at..].len() - s[at..].trim_start().len();
    if ws == 0 {
        0
    } else {
        at + ws
    }
}

/// `_CE\d+(?:\.\d+)?$`: the collision energy tag at the end of a name (`Caffeine_CE15`); the length to keep.
fn without_ce_suffix(s: &str) -> &str {
    let tail_ok = |t: &str| {
        let (int, frac) = t.split_once('.').map_or((t, None), |(a, b)| (a, Some(b)));
        let digits = |x: &str| !x.is_empty() && x.bytes().all(|c| c.is_ascii_digit());
        digits(int) && frac.is_none_or(digits)
    };
    for (i, _) in s.match_indices("_CE") {
        if tail_ok(&s[i + 3..]) {
            return &s[..i];
        }
    }
    s
}

/// Strips database prefixes, instrument suffixes and leading accessions from a library compound name (GNPS2 and mzMine library hits share the format).
pub fn clean_library_hit_name(name: &str) -> String {
    let mut n = name.trim().trim_matches('"').trim().to_string();
    for p in DB_PREFIXES {
        n = n.replace(p, "");
    }
    n = n.split('|').next().unwrap_or("").to_string();
    for s in INSTR_SUFFIXES {
        n = n.replace(s, "");
    }
    let n = n.trim();
    let n = n[accession_len(n)..].trim();
    without_ce_suffix(n).trim().to_string()
}
