//! Formulas with elements outside the 14 of the small mass table of `elements` (`Zn(HCOO)(CH3CN)2`): the reading of the isotope pattern and of the mass of a
//! formula, and the lenient element counts. A capitalised letter followed by a lowercase one is one element whenever the pair is in the nuclide table (`Fe`, `Co`, `Cu`, `Hg`);
//! `CO`, `CH3OH`, `HCN` and `NO` (uppercase second letters) and lower-case spellings (`co` = C + O) read as before. The strict `parse_formula` refuses an element
//! outside its table.

pub mod grammar;

use crate::elements::{mass_of, nuclide, parse_with, Formula};
use crate::error::Result;

/// Lenient element counts of a formula text, for reading what other tools wrote (`C9H10N2O` and `N2OC9H10` are equal).
/// Anything that is not an element symbol (charge signs, brackets, spaces) is skipped, a missing or unreadable count (too many
/// digits for `u64`) is 1, repeated symbols add up, and symbols are not checked against the element table.
pub fn parse_formula_lenient(s: &str) -> std::collections::BTreeMap<String, u64> {
    let b = s.as_bytes();
    let mut d = std::collections::BTreeMap::new();
    let mut i = 0;
    while i < b.len() {
        if !b[i].is_ascii_uppercase() {
            i += 1;
            continue;
        }
        let mut j = i + 1;
        if j < b.len() && b[j].is_ascii_lowercase() {
            j += 1;
        }
        let k = j;
        while j < b.len() && b[j].is_ascii_digit() {
            j += 1;
        }
        let n = s[k..j].parse().unwrap_or(1);
        let c = d.entry(s[i..k].to_string()).or_insert(0u64);
        *c = c.saturating_add(n);
        i = j;
    }
    d
}

/// `parse_formula` that also reads every two-letter element of the nuclide table (`Zn`, `Fe`, `Co`, `Cu`, `Ni`, `Ca`, `Cd`, `Hg`...) when typed capital + lowercase.
pub fn parse_formula_any(s: &str) -> Result<Formula> {
    parse_with(s, &|e| {
        mass_of(e).is_some() || (e.len() > 1 && nuclide(e, None).is_some())
    })
}

/// Mass of an element of the small table, else of the most abundant isotope of the nuclide table (`Zn` 63.9291).
pub fn mono_any(e: &str) -> Option<f64> {
    mass_of(e).or_else(|| nuclide(e, None).map(|x| x.1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::{mass, parse_formula};

    #[test]
    fn a_metal_and_nested_groups_are_read() {
        let f = parse_formula_any("zn(hcoo)(ch3cn)2").unwrap();
        assert_eq!(f[0], ("Zn".to_string(), 1));
        assert!(parse_formula_any("Xx2").is_err() && parse_formula_any("(").is_err());
        // a group left open while typing is closed at the end
        assert_eq!(
            parse_formula_any("Zn(HCOO").unwrap(),
            parse_formula_any("Zn(HCOO)").unwrap()
        );
        assert_eq!(
            parse_formula_any("(ZnO").unwrap(),
            parse_formula_any("ZnO").unwrap()
        );
        assert_eq!(
            parse_formula("C(OH").unwrap(),
            parse_formula("C(OH)").unwrap()
        );
        assert!((mass(&f) - 190.9799).abs() < 1e-3);
        // the strict reading (the Python one) is unchanged for the elements outside its table; Zn and Mn joined it (metal complexes of the catalogue)
        assert!(parse_formula("Fe").is_err());
        assert_eq!(parse_formula("Zn").unwrap()[0], ("Zn".to_string(), 1));
        // a real symbol outside its table is refused, never read as other elements: `Co` as C + O gave a wrong mass with no error
        for f in ["Co", "C10H10Ni", "C12H28Sn", "CdCl2", "C63H88CoN14O14P"] {
            assert_eq!(
                parse_formula(f).unwrap_err().key,
                "err.formula.element",
                "{f}"
            );
        }
        assert_eq!(parse_formula("co").unwrap(), parse_formula("CO").unwrap());
    }

    #[test]
    fn metals_whose_first_letter_is_an_element_are_read() {
        for (t, el) in [
            ("Fe", "Fe"),
            ("Co", "Co"),
            ("Cu", "Cu"),
            ("Ni", "Ni"),
            ("Ca", "Ca"),
            ("Cd", "Cd"),
            ("Hg", "Hg"),
        ] {
            let f = parse_formula_any(&format!("{t}Cl2")).unwrap();
            assert_eq!(f[0], (el.to_string(), 1), "{t}");
            assert!(mono_any(el).unwrap() > 39.0);
        }
        let f = parse_formula_any("Fe(C5H5)2").unwrap();
        assert_eq!(
            f,
            vec![("Fe".into(), 1), ("C".into(), 10), ("H".into(), 10)]
        );
    }

    #[test]
    fn uppercase_pairs_and_lower_case_spellings_read_as_before() {
        for t in [
            "CO", "CH3OH", "HCN", "NO", "CO2", "co", "NO2", "CH3CN", "(CH3)2CO",
        ] {
            assert_eq!(
                parse_formula_any(t).unwrap(),
                parse_formula(t).unwrap(),
                "{t}"
            );
        }
        assert_eq!(
            parse_formula_any("CO").unwrap(),
            vec![("C".into(), 1), ("O".into(), 1)]
        );
    }
}
