//! Formulas with elements outside the 14 of the small mass table of `elements` (`Zn(HCOO)(CH3CN)2`): the reading of the isotope pattern and of the mass of a
//! formula, and the lenient element counts. A capitalised letter followed by a lowercase one is one element whenever the pair is in the nuclide table (`Fe`, `Co`, `Cu`, `Hg`);
//! `CO`, `CH3OH`, `HCN` and `NO` (uppercase second letters) and lower-case spellings (`co` = C + O) read as before. The strict `parse_formula` refuses an element
//! outside its table.

pub mod grammar;

use crate::elements::{mass_of, normalize_formula, nuclide, parse_with, Formula};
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

/// The elements of one letter outside the small table.
const RARE: [char; 5] = ['B', 'V', 'W', 'U', 'Y'];

/// `parse_formula` that also reads every two-letter element of the nuclide table (`Zn`, `Fe`, `Co`, `Cu`, `Ni`, `Ca`, `Cd`, `Hg`...) when typed capital + lowercase,
/// the one-letter elements of `RARE` in a text that only a formula can be, and `Ac` as acetyl (`Zn(OAc)2`, `Ac2O`; actinium is `[227Ac]`).
pub fn parse_formula_any(s: &str) -> Result<Formula> {
    let rare = with_rare(&normalize_formula(s));
    parse_with(s, &|e| {
        mass_of(e).is_some() || ((rare || e.len() > 1) && nuclide(e, None).is_some())
    })
}

/// A formula with an element of `RARE` counts an atom that carbon chemistry has (`C6H7BO2`, `UO2`, `B(OH)3`); `PCB153`, `UV328`, `BP3` and `PFBS` are names and
/// stay unread.
fn with_rare(s: &str) -> bool {
    let c: Vec<char> = s.chars().collect();
    let (mut rare, mut count, mut partner, mut i) = (false, false, false, 0);
    while i < c.len() {
        let two = c.get(i + 1).is_some_and(char::is_ascii_lowercase);
        if RARE.contains(&c[i]) && !two {
            rare = true;
            i += 1;
            while c.get(i).is_some_and(char::is_ascii_digit) {
                i += 1;
            }
            continue;
        }
        count |= c[i].is_ascii_digit();
        partner |= match (c[i], two) {
            ('C' | 'H' | 'N' | 'O' | 'F' | 'S', false) => true,
            ('C', true) => c[i + 1] == 'l',
            ('B', true) => c[i + 1] == 'r',
            _ => false,
        };
        i += 1 + usize::from(two);
    }
    rare && count && partner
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

    #[test]
    fn one_letter_elements_are_read_in_a_formula_and_not_in_a_name() {
        for (t, el, mono) in [
            ("C6H7BO2", "B", 122.0539),
            ("B(OH)3", "B", 62.0175),
            ("VO5C10H14", "V", 265.0281),
            ("WF6", "W", 297.9414),
            ("UO2", "U", 270.0406),
            ("YCl3", "Y", 193.8124),
        ] {
            let f = parse_formula_any(t).unwrap();
            assert!(f.iter().any(|(e, _)| e == el), "{t}");
            let m: f64 = f
                .iter()
                .map(|(e, n)| mono_any(e).unwrap() * *n as f64)
                .sum();
            assert!((m - mono).abs() < 1e-3, "{t}: {m}");
            // the strict reading, the Python one, is unchanged
            assert_eq!(parse_formula(t).unwrap_err().key, "err.formula.element");
        }
        for t in ["PCB153", "UV328", "BP3", "PVC", "PFBS", "HHCB", "B12", "U"] {
            assert_eq!(
                parse_formula_any(t).unwrap_err().key,
                "err.formula.element",
                "{t}"
            );
        }
    }

    #[test]
    fn ac_is_acetyl_and_actinium_only_as_an_isotope() {
        for (t, same) in [
            ("Zn(OAc)2", "ZnC4H6O4"),
            ("AcOH", "C2H4O2"),
            ("Ac2O", "C4H6O3"),
            ("NaOAc", "C2H3NaO2"),
            ("C6H5OAc", "C8H8O2"),
        ] {
            let sorted = |t| {
                let mut f = parse_formula_any(t).unwrap();
                f.sort();
                f
            };
            assert_eq!(sorted(t), sorted(same), "{t}");
            assert!(parse_formula(t).is_err(), "{t}");
        }
        let f = parse_formula_any("[227Ac]Cl3").unwrap();
        assert!(f.iter().any(|(e, _)| e == "227Ac"), "{f:?}");
    }
}
