//! Which fatty acyl chain of a glycerophospholipid candidate the spectrum supports: in negative mode each acyl leaves its carboxylate, [RCOO]-.
//! Read from the candidate's shorthand name ("PE 16:0_18:1"); ether chains and other classes get no entry, never a guess.

use super::SpectrumMatch;
use crate::frag_tol::FragTol;

/// A query peak under this share of the base peak does not support a chain.
const MIN_REL: f64 = 0.01;
const CARBON: f64 = 12.0;
const HYDROGEN: f64 = 1.007_825_032_07;
const OXYGEN: f64 = 15.994_914_619_56;
const ELECTRON: f64 = 0.000_548_579_909_07;
const CLASSES: [&str; 13] = [
    "PC", "PE", "PG", "PS", "PI", "PA", "BMP", "LPC", "LPE", "LPG", "LPS", "LPI", "LPA",
];

/// One declared chain: the m/z of its carboxylate and whether the query and the library spectrum hold it.
#[derive(Debug, Clone, PartialEq)]
pub struct ChainEvidence {
    pub chain: String,
    pub mz: f64,
    pub in_query: bool,
    pub in_library: bool,
}

/// The acyl chains a shorthand name declares, as (label, carbons, double bonds); a repeated chain once.
fn declared(name: &str) -> Vec<(&str, u32, u32)> {
    let Some((class, rest)) = name.split_once(' ') else {
        return Vec::new();
    };
    if !CLASSES.contains(&class) {
        return Vec::new();
    }
    let mut out: Vec<(&str, u32, u32)> = Vec::new();
    for part in rest.split(['_', '/']) {
        let label = part.split([';', '(', ' ']).next().unwrap_or_default();
        let Some((c, d)) = label.split_once(':') else {
            continue; // an ether chain ("O-16") or not a chain
        };
        let (Ok(c), Ok(d)) = (c.parse::<u32>(), d.parse::<u32>()) else {
            continue;
        };
        if (2..=60).contains(&c) && 2 * d < c && !out.iter().any(|o| o.0 == label) {
            out.push((label, c, d));
        }
    }
    out
}

/// m/z of the carboxylate C(c) H(2c - 2d - 1) O2.
fn carboxylate(c: u32, d: u32) -> f64 {
    CARBON * f64::from(c) + HYDROGEN * f64::from(2 * c - 2 * d - 1) + 2.0 * OXYGEN + ELECTRON
}

pub(super) fn evidence(
    name: &str,
    m: &SpectrumMatch,
    query_mz: &[f64],
    query_it: &[f64],
    polarity: i8,
    frag: FragTol,
) -> Vec<ChainEvidence> {
    if polarity >= 0 {
        return Vec::new();
    }
    let base = query_it.iter().fold(0.0_f64, |a, &b| a.max(b));
    (declared(name).into_iter())
        .map(|(label, c, d)| {
            let mz = carboxylate(c, d);
            let near = |x: f64| (x - mz).abs() <= frag.at(mz);
            ChainEvidence {
                chain: label.to_string(),
                mz,
                in_query: (query_mz.iter().zip(query_it))
                    .any(|(&x, &y)| near(x) && y >= MIN_REL * base),
                in_library: m.library_mz.iter().any(|&x| near(x)),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{carboxylate, declared};

    #[test]
    fn the_chains_of_a_name_and_their_carboxylates() {
        assert_eq!(declared("PE 16:0_18:1"), [("16:0", 16, 0), ("18:1", 18, 1)]);
        assert_eq!(declared("PC 18:1/18:1"), [("18:1", 18, 1)]);
        assert_eq!(declared("LPE 20:4"), [("20:4", 20, 4)]);
        assert_eq!(declared("PE O-16:0_18:1"), [("18:1", 18, 1)]);
        assert!(declared("TG 16:0_18:1_18:1").is_empty());
        assert!(declared("Palmitic acid").is_empty());
        // Palmitate C16H31O2- and oleate C18H33O2-.
        assert!((carboxylate(16, 0) - 255.2330).abs() < 1e-4);
        assert!((carboxylate(18, 1) - 281.2486).abs() < 1e-4);
    }
}
