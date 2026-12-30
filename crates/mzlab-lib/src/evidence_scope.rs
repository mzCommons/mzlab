//! How far one library match supports the structure of its reference (`evidence_scope` of `libmatch/1` and `candidates/1`): the reference keeps its full key,
//! the scope says what the spectrum alone can tell. It never depends on the score, the level or the choice of the analyst.

use crate::libinfo::Kind;
use crate::search::Tol;

/// From this half-width (Da) a precursor window is nominal: isobars of other formulas are inside it.
const NOMINAL_DA: f64 = 0.1;

/// Standard 14-character InChIKey connectivity block (uppercased), accepted only from a bare 14-letter block or a well-formed 27-character full key.
pub fn connectivity_key(inchikey: &str) -> Option<String> {
    let s = inchikey.trim();
    let b = s.as_bytes();
    let bare = b.len() == 14 && b.iter().all(u8::is_ascii_alphabetic);
    (bare || has_full_inchikey(s)).then(|| s[..14].to_ascii_uppercase())
}

/// True only when `inchikey` has the full 27-character `14-10-1` ASCII alphabetic InChIKey format.
pub fn has_full_inchikey(inchikey: &str) -> bool {
    let b = inchikey.trim().as_bytes();
    b.len() == 27
        && b[14] == b'-'
        && b[25] == b'-'
        && b[..14].iter().all(u8::is_ascii_alphabetic)
        && b[15..25].iter().all(u8::is_ascii_alphabetic)
        && b[26].is_ascii_alphabetic()
}

/// True for a lipid shorthand with chains (`PC 16:0/18:1`, `Cer d18:1/16:0`): its key fixes chain and double-bond positions, which MS/MS does not, so the match
/// never supports that connectivity.
fn names_lipid_chains(name: &str) -> bool {
    let s = name.trim();
    let class = s.find([' ', '(']).unwrap_or(0);
    let (class, rest) = s.split_at(class);
    if !(2..=8).contains(&class.len())
        || !class.starts_with(|c: char| c.is_ascii_uppercase())
        || !class.bytes().all(|b| b.is_ascii_alphanumeric())
    {
        return false;
    }
    let rest = rest.trim_start_matches([' ', '(']);
    // the linkage or sphingoid base mark before the first chain
    let rest = ["O-", "P-", "d", "t", "m"]
        .iter()
        .find_map(|p| rest.strip_prefix(p))
        .unwrap_or(rest);
    let carbons: String = rest.chars().take_while(char::is_ascii_digit).collect();
    let bonds = rest[carbons.len()..].strip_prefix(':');
    carbons.parse::<u32>().is_ok_and(|c| c >= 2)
        && bonds.is_some_and(|b| b.starts_with(|c: char| c.is_ascii_digit()))
}

/// No achiral spectrum tells the absolute configuration or the double-bond geometry of a reference.
pub const STEREO: &str = "unconfirmed";

/// What a match supports and the comparison behind it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scope {
    /// `connectivity`, `candidate` (one structure among those the evidence cannot tell apart) or `analog` (a related structure, never the reference).
    pub resolution: &'static str,
    pub basis: &'static str,
}

impl Scope {
    /// A tandem spectrum against a reference of the precursor window `tol`: a measured one supports the connectivity its key states, a predicted one or a nominal
    /// window only a candidate. An analogue is never the reference.
    pub fn ms2(name: &str, inchikey: &str, analog: bool, kind: Option<Kind>, tol: Tol) -> Scope {
        let nominal = matches!(tol, Tol::Da(d) if d >= NOMINAL_DA);
        let (resolution, basis) = match (analog, kind) {
            (true, _) => ("analog", "analog_ms2"),
            (_, Some(Kind::InSilico)) => ("candidate", "in_silico_ms2"),
            _ if nominal => ("candidate", "nominal_ms2"),
            _ if connectivity_key(inchikey).is_some() && !names_lipid_chains(name) => {
                ("connectivity", "exact_ms2")
            }
            _ => ("candidate", "exact_ms2"),
        };
        Scope { resolution, basis }
    }

    /// An electron-ionisation spectrum has no precursor to check, so isomers and homologues stay open.
    pub fn ei() -> Scope {
        Scope {
            resolution: "candidate",
            basis: "ei",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lipid_chains_are_not_supported_connectivity() {
        let key = "AAAAAAAAAAAAAA-BBBBBBBBBB-N";
        let of = |name| Scope::ms2(name, key, false, None, Tol::Ppm(10.0)).resolution;
        for lipid in [
            "PC 16:0/18:1(9Z)",
            "TG(16:0/18:1/18:2)",
            "Cer d18:1/16:0",
            "PE O-16:0_20:4",
            "FA 18:1",
        ] {
            assert_eq!(of(lipid), "candidate", "{lipid}");
        }
        for other in [
            "Caffeine",
            "Complex (1:1)",
            "Acid Red 18",
            "PC",
            "2:4-Dichlorophenol",
        ] {
            assert_eq!(of(other), "connectivity", "{other}");
        }
    }
}
