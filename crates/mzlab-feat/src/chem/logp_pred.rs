//! The predicted logP of the structure of a product (`change.logp_pred` of `interp/1`, the column `logp_pred` of the products table): Wildman-Crippen from
//! `mzlab-mol`, the same tables that give the logP of Drawing (`descriptors/1`, #7260). Native, site and app call this one function, so the bytes are the same.

use mzlab_mol::Mol;

/// Crippen logP of a SMILES, two decimals; for a salt or a mixture (`A.B`) the heaviest part that has atomic weights. `None` when the text does not read.
pub fn of(smiles: &str) -> Option<f64> {
    let d = smiles
        .split('.')
        .filter_map(|p| Some(Mol::from_smiles(p).ok()?.descriptors()))
        .filter(|d| d.mw.is_some())
        .max_by(|a, b| a.mw.partial_cmp(&b.mw).unwrap_or(std::cmp::Ordering::Equal))?;
    Some(mzlab_core::json::round(d.logp, 2) + 0.0) // + 0.0: a tiny negative value is 0, not -0
}

#[cfg(test)]
mod tests {
    use super::of;

    #[test]
    fn it_is_the_crippen_number_of_the_heaviest_part_to_two_decimals() {
        assert_eq!(of("c1ccccc1"), Some(1.69));
        assert!(
            of("CCO").is_some_and(|v| v.is_sign_positive()),
            "ethanol rounds to 0, not to -0"
        );
        assert_eq!(of("not a smiles"), None);
        assert_eq!(of("c1ccccc1.[Na+].[Cl-]"), of("c1ccccc1"));
    }
}
