//! The query ion read as another adduct: its precursor is moved to the m/z the same compound has as the polarity's default adduct ([M+H]+ or [M-H]-),
//! which is how the libraries are mostly written. The shifts are the engine's adduct table; the peaks are not touched (their own fragments may differ).

use mzlab_core::adduct_table::ion_terms;

/// The precursor the library would hold for the compound that `prec` is the `adduct` ion of; `None` for a name the table does not hold, a multiple or
/// multiply charged one, or one of the other polarity than `pol` (1 or -1; 0 = not stated: the adduct states it). With it, the polarity of the ion.
pub fn as_default_adduct(prec: f64, adduct: &str, pol: i8) -> Option<(f64, i8)> {
    let one = |name: &str| ion_terms(name).filter(|(k, _, z)| *k == 1 && z.abs() == 1);
    let (_, shift, z) = one(adduct)?;
    let sign = if z < 0 { -1 } else { 1 };
    let pol = if pol == 0 { sign } else { pol.signum() };
    let (_, base, _) = one(if pol < 0 { "[M-H]-" } else { "[M+H]+" })?;
    (sign == pol).then_some((prec - shift + base, pol))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sodium_ion_becomes_the_protonated_mass() {
        let (m, _) = as_default_adduct(200.0 + 22.98922, "[M+Na]+", 1).unwrap();
        assert!((m - (200.0 + 1.00728)).abs() < 2e-3, "{m}");
        assert!(as_default_adduct(100.0, "[M+Na]+", -1).is_none());
        assert!(as_default_adduct(100.0, "[M+nope]+", 1).is_none());
        let (m, pol) = as_default_adduct(100.0, "[M-H]-", 0).unwrap();
        assert!((m - 100.0).abs() < 1e-9 && pol == -1);
    }
}
