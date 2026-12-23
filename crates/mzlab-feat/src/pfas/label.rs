//! Ions that may be internal standards labelled with 13C (`labelled` of `pfas/1`). The formula search has no 13C, so such an ion got the formula of something else.
//! Two signs, each written in the output: the unlabelled compound at the same RT, n x 13C - 12C lighter, and the neutral loss of 13CO2 in the MS2. The mass alone is no
//! sign: 13C4 of a perfluoro acid and a formula with H4 S less one O2 are the same within 1 ppm.

use crate::flow_ms2::Table;
use crate::pfas::atoms;
use crate::sortc::SortC;
use mzlab_core::elements::mass_of;
use mzlab_core::json::Out;

/// The labels looked for: from two 13C (one is the M+1 of any ion) to the most a PFAS standard is sold with, and some more.
pub const N13C: std::ops::RangeInclusive<u32> = 2..=14;
/// A labelled standard elutes with its compound: the RTs agree within this, in minutes.
pub const RT_TOL: f64 = 0.1;
/// The row is no natural isotope of the lighter one when its area is above this many times the area of that isotope, in one sample at least.
const OVER_NATURAL: f64 = 5.0;
const P13C: f64 = 0.0107;

/// 13C minus 12C.
pub fn step() -> f64 {
    mass_of("13C").unwrap_or(0.0) - mass_of("C").unwrap_or(0.0)
}

/// The compound an ion may be the labelled form of: its row in the table, its formula and the 13C that make the difference.
#[derive(Clone, Debug, PartialEq)]
pub struct Native {
    pub row: usize,
    pub formula: String,
    pub n: u32,
}

/// The rows of a table by m/z, to look for the lighter partner of an ion.
pub struct Partners<'a> {
    t: &'a Table,
    /// (m/z, RT, row)
    by_mz: Vec<(f64, f64, usize)>,
}

fn area(t: &Table, row: usize, col: usize) -> f64 {
    let cell = t.rows[row].get(col).map_or("", String::as_str);
    cell.parse().unwrap_or(0.0)
}

/// The height of the isotope with `n` 13C over the lightest one, for `c` carbons.
fn natural(c: u32, n: u32) -> f64 {
    let odds = P13C / (1.0 - P13C);
    (0..n)
        .map(|i| f64::from(c - i) / f64::from(i + 1) * odds)
        .product()
}

impl<'a> Partners<'a> {
    pub fn new(t: &'a Table) -> Partners<'a> {
        let num = |r: &[String], k: usize| r.get(k).and_then(|x| x.parse::<f64>().ok());
        let mut by_mz: Vec<(f64, f64, usize)> = t
            .rows
            .iter()
            .enumerate()
            .filter_map(|(i, r)| Some((num(r, t.mz)?, num(r, t.rt)?, i)))
            .filter(|x| x.0.is_finite() && x.1.is_finite())
            .collect();
        by_mz.sortc_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)));
        Partners { t, by_mz }
    }

    /// The partner of the ion `row` (`mz`, `rt`): the one whose distance is nearest to a whole number of 13C, within `tol_ppm`, whose `formula` has fluorine and that many
    /// carbons, of which the ion is no natural isotope and that has no partner itself. Two 13C without areas are not told from the M+2, so they are no partner.
    pub fn native(
        &self,
        (row, mz, rt): (usize, f64, f64),
        tol_ppm: f64,
        formula: &dyn Fn(f64) -> Option<String>,
    ) -> Option<Native> {
        let mut has_partner = std::collections::HashMap::new();
        let mut formulas = std::collections::HashMap::new();
        self.native_memo(
            (row, mz, rt),
            tol_ppm,
            formula,
            &mut has_partner,
            &mut formulas,
        )
    }

    fn native_memo(
        &self,
        (row, mz, rt): (usize, f64, f64),
        tol_ppm: f64,
        formula: &dyn Fn(f64) -> Option<String>,
        has_partner: &mut std::collections::HashMap<usize, bool>,
        formulas: &mut std::collections::HashMap<usize, Option<String>>,
    ) -> Option<Native> {
        let (step, tol) = (step(), tol_ppm * 1e-6 * mz);
        let from = mz - f64::from(*N13C.end()) * step - tol;
        let mut near: Vec<(f64, u32, (f64, f64, usize))> = self.by_mz
            [self.by_mz.partition_point(|x| x.0 < from)..]
            .iter()
            .take_while(|x| x.0 < mz - 1.5 * step)
            .filter(|x| (x.1 - rt).abs() <= RT_TOL)
            .filter_map(|&x| {
                let n = ((mz - x.0) / step).round();
                let off = (mz - x.0 - n * step).abs();
                (off <= tol && N13C.contains(&(n as u32))).then_some((off, n as u32, x))
            })
            .collect();
        near.sortc_by(|a, b| a.0.total_cmp(&b.0).then(a.2 .2.cmp(&b.2 .2)));
        for (_, n, light) in near {
            let at = light.2;
            let Some(f) = formulas
                .entry(at)
                .or_insert_with(|| formula(light.0))
                .clone()
            else {
                continue;
            };
            let c = atoms(&f, "C");
            if c < n || !self.added(row, at, natural(c, n), n) {
                continue;
            }
            // of two standards with a different label the lighter is no unlabelled compound of the other: go down to the one without a partner, or say none
            let light_has = match has_partner.get(&at).copied() {
                Some(v) => v,
                None => {
                    let v = self
                        .native_memo(
                            (light.2, light.0, light.1),
                            tol_ppm,
                            formula,
                            has_partner,
                            formulas,
                        )
                        .is_some();
                    has_partner.insert(at, v);
                    v
                }
            };
            if !light_has {
                return Some(Native {
                    row: at,
                    formula: f,
                    n,
                });
            }
        }
        None
    }

    fn added(&self, row: usize, light: usize, natural: f64, n: u32) -> bool {
        if self.t.areas.is_empty() {
            return n > 2;
        }
        self.t.areas.iter().any(|(_, k)| {
            let a = area(self.t, row, *k);
            a > 0.0 && a > OVER_NATURAL * natural * area(self.t, light, *k)
        })
    }
}

/// `C8F15O2` with `n` of its carbons labelled: `[13C]4C4F15O2`.
pub fn labelled_formula(formula: &str, n: u32) -> String {
    let c = atoms(formula, "C");
    if n == 0 || c == 0 {
        return formula.to_string();
    }
    let labelled = n.min(c);
    let left = match c - labelled {
        0 => String::new(),
        1 => "C".to_string(),
        k => format!("C{k}"),
    };
    let b = formula.as_bytes();
    let mut rest = String::with_capacity(formula.len());
    let (mut i, mut replaced) = (0usize, false);
    while i < b.len() {
        if b[i] == b'[' {
            let s = i;
            i += 1;
            while i < b.len() && b[i] != b']' {
                i += 1;
            }
            if i < b.len() {
                i += 1;
            }
            rest.push_str(&formula[s..i]);
            continue;
        }
        if !b[i].is_ascii_uppercase() {
            if let Some(ch) = formula[i..].chars().next() {
                rest.push(ch);
                i += ch.len_utf8();
            }
            continue;
        }
        let s = i;
        i += 1;
        while i < b.len() && b[i].is_ascii_lowercase() {
            i += 1;
        }
        let sym = &formula[s..i];
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if sym == "C" && !replaced {
            replaced = true;
            continue;
        }
        rest.push_str(&formula[s..i]);
    }
    format!("[13C]{labelled}{left}{rest}")
}

/// The fields `formula` (null), `candidates` and `labelled` of an ion that may be a labelled standard; `instead_of` is the unlabelled formula the search would give.
pub fn fields(
    out: &mut Out,
    native: Option<(&Native, &str, f64)>,
    loss: bool,
    instead_of: Option<&str>,
    candidates: i64,
) {
    out.raw(",\"formula\":null,\"candidates\":")
        .int(candidates)
        .raw(",\"labelled\":{\"evidence\":[");
    let signs = [
        native.map(|_| "\"native\""),
        loss.then_some("\"loss_13CO2\""),
    ];
    let signs: Vec<&str> = signs.into_iter().flatten().collect();
    out.raw(&signs.join(",")).raw("]");
    if let Some((x, id, mz)) = native {
        out.raw(",\"n13c\":")
            .int(i64::from(x.n))
            .raw(",\"formula\":")
            .str(&labelled_formula(&x.formula, x.n));
        out.raw(",\"native\":{\"id\":")
            .str(id)
            .raw(",\"mz\":")
            .num(mz)
            .raw(",\"formula\":")
            .str(&x.formula)
            .raw("}");
    }
    out.raw(",\"instead_of\":");
    match instead_of {
        Some(f) => out.str(f),
        None => out.raw("null"),
    };
    out.raw("}");
}

#[cfg(test)]
#[path = "label_tests.rs"]
mod tests;
