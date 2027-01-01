//! What a public suspect list calls its columns (#9379): CompTox, NORMAN and PubChem write `PREFERRED_NAME`, `MOLECULAR_FORMULA` or `Exact mass` where mzLab
//! writes `name`, `formula` and `mass`. A name of mzLab always wins. A row without a formula takes the one of its SMILES.

use crate::parent_formula::{smiles_charge, smiles_formula};
use mzlab_core::elements;

/// The mass of the list and the one of the SMILES are the same compound within this (Da): lists round the mass to two decimals or more.
pub(super) const SAME_MASS: f64 = 0.01;

/// The header of the CSV: lower case, and the same with one `_` for each run of other signs.
pub(super) struct Header {
    exact: Vec<String>,
    plain: Vec<String>,
}

impl Header {
    pub fn new(cells: &[String]) -> Header {
        let exact: Vec<String> = cells.iter().map(|h| h.to_ascii_lowercase()).collect();
        let plain = |h: &String| {
            let words = h.split(|c: char| !c.is_ascii_alphanumeric());
            words
                .filter(|w| !w.is_empty())
                .collect::<Vec<_>>()
                .join("_")
        };
        Header {
            plain: exact.iter().map(plain).collect(),
            exact,
        }
    }

    /// The first column with one of these names, as written.
    pub fn own(&self, names: &[&str]) -> Option<usize> {
        self.exact.iter().position(|h| names.contains(&h.as_str()))
    }

    /// The first column with one of the names of mzLab (`own`), else the first of the names in `others` that the file has.
    pub fn find(&self, own: &[&str], others: &[&str]) -> Option<usize> {
        let named = |n: &&str| self.plain.iter().position(|h| h == n);
        self.own(own)
            .or_else(|| own.iter().chain(others).find_map(named))
    }
}

pub(super) const NAME: &[&str] = &[
    "preferred_name",
    "compound_name",
    "substance_name",
    "chemical_name",
    "compound",
    "substance",
];
pub(super) const KEY: &[&str] = &["standard_inchikey", "stdinchikey"];
pub(super) const SMILES: &[&str] = &["canonical_smiles", "isomeric_smiles"];
pub(super) const FORMULA: &[&str] = &["molecular_formula", "chemical_formula", "sum_formula"];
pub(super) const MASS: &[&str] = &["exact_mass", "monoiso_mass"];

/// The formula (Hill text) and the mass a SMILES gives to a row without a formula. `None` for a salt or a mixture, for an ion, and when the list gives
/// another mass: the row stays as the list says.
pub(super) fn of_smiles(smiles: &str, mass: Option<f64>) -> Option<(String, f64)> {
    if smiles.is_empty() || smiles.contains(['.', '*']) || smiles_charge(smiles) != 0 {
        return None;
    }
    let f = smiles_formula(smiles).ok().filter(|f| !f.is_empty())?;
    let own = elements::mass(&f);
    let same = mass.is_none_or(|m| (m - own).abs() <= SAME_MASS);
    same.then(|| (elements::fmt(&f), own))
}

#[cfg(test)]
#[path = "columns_tests.rs"]
mod tests;
