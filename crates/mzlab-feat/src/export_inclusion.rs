//! The inclusion list written from the expected products of a plan (`tp/2` rows or hypotheses) and the adducts chosen: one row per product and adduct,
//! with an RT window around the expected RT, in the columns of the list of mzFinder (`finder_base::inclusion::inclusion_row`), sorted by RT. Used by the
//! `export.inclusion` step; it never raises a level and adds no verdict.

use crate::sortc::SortC;
use mzlab_core::elements;
use mzlab_core::error::Result;

use crate::contaminant::{Check, Evidence};
use crate::finder_base::inclusion::{inclusion_row, num, INCLUSION_HEADER};
use mzlab_core::json::round;

/// A product expected in the samples: neutral formula, expected RT in minutes and the priority written in the note.
#[derive(Debug, Clone, PartialEq)]
pub struct Expected {
    pub formula: String,
    pub rt: f64,
    pub priority: f64,
    /// The observed ion m/z of a row that has no formula (a unit-resolution product): listed as it is, once, whatever the adducts; `formula` is then its label.
    pub ion_mz: Option<f64>,
}

/// The inclusion list: every product in every adduct of `adducts` (names of `elements::adducts`), RT window `rt ± half_window` minutes (start not
/// below 0), rows sorted by RT start, then m/z, then formula. An adduct unknown to the table is an error.
pub fn inclusion_expected(
    products: &[Expected],
    adducts: &[&str],
    half_window: f64,
) -> Result<String> {
    let mut ions = Vec::new();
    for a in adducts {
        let shift = elements::ion_mz(0.0, a).ok_or_else(|| {
            mzlab_core::error::Error::new("error.export.adduct").with("adduct", a)
        })?;
        ions.push(shift);
    }
    inclusion_expected_by(products, &ions, half_window)
}

/// The shifts of the adducts written in `text`: names of `elements::adducts` separated by commas, or a list of the user (`liste/1`, a CSV with the header
/// `name;delta;charge;comment`), whose shift is the mass of the change of formula minus the electrons of the charge. Only single charges go in this list.
pub fn adduct_shifts(text: &str) -> Result<Vec<f64>> {
    use mzlab_core::error::Error;
    let first = text
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with('#'));
    if first.is_some_and(|l| l.to_lowercase().starts_with("name")) {
        let list = crate::lists::from_csv(crate::lists::Kind::Adducts, text).map_err(|e| {
            let e = &e[0];
            Error::new(e.key)
                .with("line", e.line)
                .with("detail", &e.detail)
        })?;
        let crate::lists::Liste::Adducts(rows) = list else {
            return Err(Error::new("error.badListe"));
        };
        return rows
            .iter()
            .map(|a| {
                if a.charge.abs() != 1 {
                    return Err(Error::new("error.export.adduct").with("adduct", &a.name));
                }
                let mut mass = 0.0;
                for (e, n) in &a.delta {
                    let m = elements::mass_of(e)
                        .ok_or_else(|| Error::new("error.export.adduct").with("adduct", &a.name))?;
                    mass += m * *n as f64;
                }
                Ok(mass - f64::from(a.charge) * elements::ELECTRON)
            })
            .collect();
    }
    text.split(',')
        .map(str::trim)
        .filter(|a| !a.is_empty())
        .map(|a| {
            elements::ion_mz(0.0, a)
                .ok_or_else(|| Error::new("error.export.adduct").with("adduct", a))
        })
        .collect()
}

/// `inclusion_expected` for ions given by their shift (ion m/z = neutral mass + shift), the adducts of a list of the user among them.
pub fn inclusion_expected_by(
    products: &[Expected],
    shifts: &[f64],
    half_window: f64,
) -> Result<String> {
    inclusion_expected_flagged(products, shifts, half_window, None)
}

/// `inclusion_expected_by` with the blank check of a feature table: every row gets the columns `contaminant` (`yes`, `no`, `unknown`), `blank_fold`,
/// `blank_value` and `rule` (the evidence of `contaminant::Check`); no row is removed. Without a check the list is byte for byte the plain one.
pub fn inclusion_expected_flagged(
    products: &[Expected],
    shifts: &[f64],
    half_window: f64,
    check: Option<&Check>,
) -> Result<String> {
    let mut rows: Vec<(f64, f64, String, String)> = Vec::new();
    for p in products {
        let neutral = match p.ion_mz {
            Some(_) => 0.0,
            None => elements::mass(&mzlab_core::formula_any::parse_formula_any(&p.formula)?),
        };
        let own = p.ion_mz.map(|m| [m - neutral]);
        for shift in own.as_ref().map_or(shifts, |o| &o[..]) {
            let mz = neutral + shift;
            let (start, end) = ((p.rt - half_window).max(0.0), p.rt + half_window);
            let mut line = inclusion_row(mz, start, end, &p.formula, p.priority);
            if let Some(c) = check {
                line.push_str(&flag_columns(&c.judge(mz, start, end)));
            }
            rows.push((start, mz, p.formula.clone(), line));
        }
    }
    rows.sortc_by(|a, b| {
        a.0.total_cmp(&b.0)
            .then(a.1.total_cmp(&b.1))
            .then_with(|| a.2.cmp(&b.2))
    });
    let mut lines = vec![match check {
        Some(_) => format!("{INCLUSION_HEADER},{FLAG_HEADER}"),
        None => INCLUSION_HEADER.to_string(),
    }];
    lines.extend(rows.into_iter().map(|r| r.3));
    Ok(lines.join("\n"))
}

/// The header of the columns the blank check adds.
pub(crate) const FLAG_HEADER: &str = "contaminant,blank_fold,blank_value,rule";

pub(crate) fn flag_columns(e: &Evidence) -> String {
    let fold = e.fold.map_or(String::new(), |f| num(round(f, 2)));
    format!(
        ",{},{fold},{},\"{}\"",
        e.flag,
        num(mzlab_core::smallint::rounded_one(e.blank)),
        e.rule
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tim(rt: f64) -> Expected {
        // Timolol, C13H24N4O3S.
        Expected {
            formula: "C13H24N4O3S".into(),
            rt,
            priority: 1.0,
            ion_mz: None,
        }
    }

    #[test]
    fn rows_sorted_by_rt_with_window() {
        let ps = [
            tim(6.0),
            Expected {
                formula: "C13H24N4O4S".into(),
                rt: 2.0,
                priority: 2.5,
                ion_mz: None,
            },
        ];
        let csv = inclusion_expected(&ps, &["[M+H]+"], 0.5).unwrap();
        let lines: Vec<&str> = csv.lines().collect();
        assert_eq!(lines[0], "m/z,charge,RT_start_min,RT_end_min,note");
        assert!(lines[1].starts_with("333.1591,1,1.5,2.5,\"C13H24N4O4S priority 2.5\""));
        assert!(lines[2].starts_with("317.1642,1,5.5,6.5,\"C13H24N4O3S priority 1.0\""));
        assert_eq!(csv, inclusion_expected(&ps, &["[M+H]+"], 0.5).unwrap());
    }

    #[test]
    fn window_start_not_below_zero_and_unknown_adduct() {
        let csv = inclusion_expected(&[tim(0.2)], &["[M+H]+"], 0.5).unwrap();
        assert!(csv.contains(",1,0.0,0.7,"));
        assert!(inclusion_expected(&[tim(1.0)], &["[M+X]+"], 0.5).is_err());
    }
}
