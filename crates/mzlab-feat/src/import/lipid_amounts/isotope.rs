//! The molecule of a lipid from its class and sum composition, and the share of it that carries no heavy isotope: the part of a lipid a monoisotopic
//! peak measures. The neutral molecule; adducts are left out, as they cancel when lipid and standard have the same one.

use mzlab_core::isoscore::isotopes_of;

/// What a class adds to its acyl carbons: carbon, oxygen, nitrogen, phosphorus, and hydrogen beyond `2 * C - 2 * double bonds` (for a sphingolipid the
/// base is in the acyl count, with two oxygens).
pub(super) struct Head {
    pub c: u32,
    pub o: u32,
    n: u32,
    p: u32,
    h: i32,
}

pub(super) fn head(class: &str) -> Option<Head> {
    let (c, o, n, p, h) = match class {
        "FA" => (0, 2, 0, 0, 0),
        "Cer" => (0, 3, 1, 0, 1),
        "HexCer" => (6, 8, 1, 0, -1),
        "SM" => (5, 6, 2, 1, 3),
        "CAR" => (7, 4, 1, 0, -1),
        "CE" => (27, 2, 0, 0, -10),
        "MG" => (3, 4, 0, 0, 0),
        "DG" => (3, 5, 0, 0, -2),
        "TG" => (3, 6, 0, 0, -4),
        "PA" => (3, 8, 0, 1, -1),
        "PE" => (5, 8, 1, 1, 0),
        "PC" => (8, 8, 1, 1, 0),
        "PS" => (6, 10, 1, 1, -2),
        "PG" => (6, 10, 0, 1, -1),
        "PI" => (9, 13, 0, 1, -3),
        "LPA" => (3, 7, 0, 1, 1),
        "LPE" => (5, 7, 1, 1, 2),
        "LPC" => (8, 7, 1, 1, 2),
        _ => return None,
    };
    Some(Head { c, o, n, p, h })
}

/// `(element, atoms)` of `PC 34:1`; `None` for a class or a name mzLab has no formula for.
pub(crate) fn formula(label: &str) -> Option<[(&'static str, u32); 5]> {
    let class = label.split_whitespace().next()?;
    let head = head(class)?;
    let (carbons, bonds, links) = super::extra::sum(label)?;
    // The sum composition writes a vinyl ether as an alkyl one with one more double bond.
    let ethers = links.split(' ').filter(|l| *l == "O-").count() as i32;
    // `;O2` of a sphingoid base counts from the two it has by default, the `;O` of an oxidised lipid adds.
    let extra_o = label.rsplit_once(";O").map_or(0, |(_, n)| {
        let n: i32 = n.parse().unwrap_or(1);
        n - if matches!(class, "Cer" | "HexCer" | "SM") {
            2
        } else {
            0
        }
    });
    let c = carbons + head.c;
    // An ether has one oxygen less and two hydrogens more than an ester.
    let h = 2 * c as i32 - 2 * bonds as i32 + head.h + 2 * ethers;
    let o = head.o as i32 - ethers + extra_o;
    let n = |v: i32| u32::try_from(v).ok();
    Some([
        ("C", c),
        ("H", n(h)?),
        ("N", head.n),
        ("O", n(o)?),
        ("P", head.p),
    ])
}

/// The share of the molecules made of the most abundant isotope of every atom.
pub(super) fn m0_share(label: &str) -> Option<f64> {
    formula(label)?.iter().try_fold(1.0, |share, &(el, atoms)| {
        let light = isotopes_of(el)?.iter().map(|i| i.1).fold(0.0, f64::max);
        Some(share * mzlab_core::powint::pow_int(light, atoms))
    })
}

#[cfg(test)]
#[path = "isotope_tests.rs"]
mod tests;
