//! The fragments of a sodium or potassium adduct that lost the metal. Their share of the peaks is shown, never scored.

use super::{assign, fmt_formula, rdbe_weight, subformula_table, Formula, FragmentHit};

/// The even-electron fragments a [M+Na]+ or [M+K]+ ion gives when it loses the metal: for each m/z the closest one within `ppm`, as in `explain`.
/// They are real (in public spectra 6 times more than by chance) but no part of the score: with them every sodium candidate explains more peaks, and
/// the wrong ones pass before the right [M+H]+.
pub fn without_metal(
    ion: &Formula,
    adduct: &str,
    mzs: &[f64],
    ppm: f64,
    max_n: i64,
) -> Vec<Option<FragmentHit>> {
    let none = || vec![None; mzs.len()];
    let metal = match adduct {
        "[M+Na]+" => "Na",
        "[M+K]+" => "K",
        _ => return none(),
    };
    let mut rest = ion.clone();
    rest.remove(metal);
    let Some(mut table) = subformula_table(&rest, "POS", "", max_n) else {
        return none();
    };
    let w: Vec<f64> = table.elements.iter().map(|e| rdbe_weight(e)).collect();
    let keep: Vec<bool> = (0..table.len())
        .map(|r| {
            let n = table.counts(r);
            let rdbe: f64 = n.iter().zip(&w).map(|(n, w)| *n as f64 * w).sum();
            rdbe.fract() != 0.0
        })
        .collect();
    let mut k = keep.iter();
    table.masses.retain(|_| k.next() == Some(&true));
    let mut k = keep.iter();
    table.cells.retain(|_| k.next() == Some(&true));
    let hit = |(row, ppm): (usize, f64)| {
        let f = table.formula(row);
        let loss = ion
            .iter()
            .map(|(e, v)| (e.clone(), v - f.get(e).copied().unwrap_or(0)))
            .collect();
        FragmentHit {
            formula: fmt_formula(&f),
            mz_th: table.mass(row),
            ppm,
            loss: fmt_formula(&loss),
        }
    };
    assign(mzs, &table, ppm)
        .into_iter()
        .map(|h| h.map(hit))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::{ion_mass, parse_formula};
    use super::*;

    #[test]
    fn only_even_electron_ions_of_a_metal_adduct_are_given() {
        // glucose with sodium: C6H11O5+ (163.06010) and C2H5O2+ (61.02841) lost the sodium; C6H12O6+. is a radical, 100.0000 is nothing
        let ion = parse_formula("C6H12O6Na");
        let radical = ion_mass(&parse_formula("C5H10O5"), "POS");
        let mz = [163.0601, 61.02841, radical, 100.0];
        let got = |adduct: &str, ion: &Formula| -> Vec<Option<(String, String)>> {
            without_metal(ion, adduct, &mz, 5.0, 100_000)
                .into_iter()
                .map(|h| h.map(|h| (h.formula, h.loss)))
                .collect()
        };
        let hit = |f: &str, l: &str| Some((f.to_string(), l.to_string()));
        let want = [
            hit("C6H11O5", "HNaO"),
            hit("C2H5O2", "C4H7NaO4"),
            None,
            None,
        ];
        assert_eq!(got("[M+Na]+", &ion), want);
        assert_eq!(
            got("[M+H]+", &parse_formula("C6H13O6")),
            [None, None, None, None]
        );
        assert_eq!(
            got("[M+K]+", &parse_formula("C6H12O6K"))[0],
            hit("C6H11O5", "HKO")
        );
    }
}
