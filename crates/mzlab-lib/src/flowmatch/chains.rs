//! Whether a spectrum holds the chains a candidate's name declares (#10135): only then may a summary keep them; `candidates/1` says `chains_proven`.

use super::{Cand, Libs};
use crate::frag_tol::FragTol;
use crate::spec::Spectrum;
use mzlab_core::elements::PROTON;

/// A query peak under this share of the base peak does not prove a chain.
const MIN_REL: f64 = 0.01;
const CARBON: f64 = 12.0;
const HYDROGEN: f64 = 1.007_825_032_07;
const OXYGEN: f64 = 15.994_914_619_56;
const NITROGEN: f64 = 14.003_074_004_8;
const WATER: f64 = 2.0 * HYDROGEN + OXYGEN;
const AMMONIA: f64 = NITROGEN + 3.0 * HYDROGEN;
/// Glycerolipids whose fatty acyls leave as neutral acids from the positive ion.
const NEUTRAL: [&str; 2] = ["TG", "DG"];
const PHOSPHO: [&str; 7] = ["PC", "PE", "PG", "PS", "PI", "PA", "BMP"];
const SPHINGO: [&str; 3] = ["Cer", "HexCer", "SM"];

/// The query a hit was found for, with what is known of its ion.
struct Ions<'a> {
    mz: &'a [f64],
    it: &'a [f64],
    /// Precursor m/z.
    prec: f64,
    pol: i8,
    adduct: &'a str,
    frag: FragTol,
}

impl Ions<'_> {
    /// The most intense query peak at `mz`, as a share of the base peak.
    fn share(&self, mz: f64) -> f64 {
        let base = self.it.iter().fold(0.0_f64, |a, &b| a.max(b));
        (self.mz.iter().zip(self.it))
            .filter(|&(&x, _)| (x - mz).abs() <= self.frag.at(mz))
            .fold(0.0_f64, |a, (_, &y)| a.max(y / base))
    }
}

/// A chain of a name: sphingoid oxygens (0 for an acyl), carbons, double bonds.
type Chain = (u32, u32, u32);

/// The chains of a shorthand name: class, (sphingoid oxygens or 0, carbons, double bonds) of each acyl or base, and the number of chain slots in use.
fn slots(name: &str) -> Option<(&str, Vec<Chain>, usize)> {
    let at = name.find([' ', '('])?;
    let (class, body) = name.split_at(at);
    let body = body.trim();
    let body = body
        .strip_prefix('(')
        .map_or(body, |b| b.strip_suffix(')').unwrap_or(b));
    let (mut list, mut used) = (Vec::new(), 0);
    let (mut depth, mut from) = (0, 0);
    let cut = body.char_indices().chain([(body.len(), '/')]);
    for (i, ch) in cut {
        match ch {
            '(' => depth += 1,
            ')' => depth -= 1,
            '/' | '_' if depth == 0 => {
                let part = body[from..i].trim();
                from = i + 1;
                let ether = part.starts_with("O-") || part.starts_with("P-");
                let prefix = match part.chars().next() {
                    Some('d') => 2,
                    Some('t') => 3,
                    Some('m') => 1,
                    _ => 0,
                };
                let part = part.trim_start_matches(['O', 'P', '-', 'd', 't', 'm']);
                let (c, rest) = part.split_once(':')?;
                let d: String = rest.chars().take_while(char::is_ascii_digit).collect();
                // the oxygens of a base are a d, t or m prefix, or a ";O2" (";2O") suffix
                let suffix = rest[d.len()..].strip_prefix(';').map_or(0, |s| match s {
                    s if s.starts_with("O2") || s.starts_with("2O") => 2,
                    s if s.starts_with("O3") || s.starts_with("3O") => 3,
                    _ => 1,
                });
                let oxygens = prefix.max(suffix);
                let (c, d) = (c.parse::<u32>().ok()?, d.parse::<u32>().ok()?);
                if c == 0 {
                    continue; // a vacant position, "0:0"
                }
                if c > 60 || 2 * d >= c {
                    return None;
                }
                used += 1;
                if !ether {
                    list.push((oxygens, c, d));
                }
            }
            _ => {}
        }
    }
    Some((class, list, used))
}

/// [base + H - H2O]+ and [base + H - 2 H2O]+ of a sphingoid base with two or one oxygen.
fn base_share(q: &Ions, oxygens: u32, c: u32, d: u32) -> f64 {
    let base = CARBON * f64::from(c)
        + HYDROGEN * f64::from(2 * c + 3 - 2 * d)
        + NITROGEN
        + OXYGEN * f64::from(oxygens);
    (1..=oxygens).fold(0.0_f64, |a, n| {
        a.max(q.share(base + PROTON - WATER * f64::from(n)))
    })
}

/// Whether the query spectrum holds the chains a candidate's name declares, so that a summary may keep them (#10135). With the sum composition known from the
/// precursor, all but one of the chains must show:
/// - negative mode, phospholipids: the carboxylate [RCOO]-;
/// - positive mode, TG and DG: the precursor less the fatty acid (and less NH3 for an ammonium adduct);
/// - positive mode, phospholipids: the same, or less the acid as a ketene;
/// - positive mode, Cer, HexCer, SM: the ions of the sphingoid base, which must be the strongest of the C14 to C22 bases (t bases lose water into the same ions and are never proven).
///
/// Every other class, mode or name gives false.
fn proven(name: &str, q: &Ions) -> bool {
    let Some((class, list, used)) = slots(name) else {
        return false;
    };
    if !SPHINGO.contains(&class) && list.iter().any(|l| l.0 > 0) {
        return false; // an oxidised acyl has another mass
    }
    if SPHINGO.contains(&class) {
        if used < 2 {
            return false;
        }
        let Some(&(oxygens, c, d)) = list.iter().find(|l| l.0 > 0) else {
            return false;
        };
        if q.pol <= 0 || oxygens > 2 {
            return false;
        }
        let claimed = base_share(q, oxygens, c, d);
        return claimed >= MIN_REL
            && (14..=22).all(|c| (0..=2).all(|d| base_share(q, 2, c, d) <= claimed));
    }
    let mut seen: Vec<(u32, u32)> = Vec::new();
    let mut declared: Vec<(u32, u32)> = Vec::new();
    for &(_, c, d) in &list {
        if declared.contains(&(c, d)) {
            continue;
        }
        declared.push((c, d));
        let acid = CARBON * f64::from(c) + HYDROGEN * f64::from(2 * c - 2 * d) + 2.0 * OXYGEN;
        let loss = q.prec
            - acid
            - if q.adduct.contains("NH4") {
                AMMONIA
            } else {
                0.0
            };
        let ions: &[f64] = match (q.pol, NEUTRAL.contains(&class), PHOSPHO.contains(&class)) {
            (p, _, true) if p < 0 => &[acid - PROTON],
            (p, true, _) if p > 0 => &[loss],
            (p, _, true) if p > 0 => &[loss, loss + WATER],
            _ => return false,
        };
        if ions.iter().any(|&mz| q.share(mz) >= MIN_REL) {
            seen.push((c, d));
        }
    }
    !seen.is_empty() && (seen.len() == declared.len() || seen.len() + 1 >= used)
}

/// The spectrum of a hit's query holds the chains the candidate's name declares.
pub(super) fn of_hit(lib: &Libs, s: &Spectrum, c: &Cand, frag: FragTol) -> bool {
    let Ok(m) = lib.lib(c.lib).meta(c.index) else {
        return false;
    };
    let ions = Ions {
        mz: &s.mz,
        it: &s.it,
        prec: s.prec,
        pol: match s.pol {
            0 if m.adduct.ends_with('-') => -1,
            0 => 1,
            p => p,
        },
        adduct: &m.adduct,
        frag,
    };
    proven(&m.name, &ions)
}

#[cfg(test)]
#[path = "chains_tests.rs"]
mod tests;
