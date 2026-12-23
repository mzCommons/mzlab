//! Do the spectra that came with the rows of one track agree? Entropy similarity of the supplied
//! peak lists (`settings.spectra[row_uid].spectrum.peaks`), the smallest value over the pairs.
//! Spectra that differ do not count as evidence; one spectrum alone is only "supplied".
use super::{Result, Value};
use mzlab_core::entropy::entropy_similarity;

/// The result for one track: `agree`, `differ`, `single` (one spectrum, nothing to compare) or `none`.
pub struct Check {
    pub verdict: &'static str,
    pub similarity: Option<f64>,
}

fn setting(s: &Value, k: &str, default: f64) -> Result<f64> {
    match s.get(k) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => v
            .f64()
            .filter(|x| x.is_finite() && *x > 0.)
            .ok_or_else(super::bad),
    }
}

/// The peaks (m/z and intensity) of the spectrum given for a row, if any.
pub fn peaks(s: &Value, uid: &str) -> Option<(Vec<f64>, Vec<f64>)> {
    let list = s.get("spectra")?.get(uid)?.get("spectrum")?.get("peaks")?;
    let Value::Arr(list) = list else { return None };
    let (mut mz, mut it) = (vec![], vec![]);
    for p in list {
        let Value::Arr(p) = p else { return None };
        mz.push(p.first()?.f64()?);
        it.push(p.get(1)?.f64()?);
    }
    (!mz.is_empty()).then_some((mz, it))
}

/// `spectrum_similarity` (default 0.7, from 0 to 1) and `spectrum_mz_da` (default 0.02) are the settings.
pub fn check(s: &Value, uids: &[&str]) -> Result<Check> {
    let min = setting(s, "spectrum_similarity", 0.7)?;
    let tol = setting(s, "spectrum_mz_da", 0.02)?;
    let all: Vec<_> = uids.iter().filter_map(|u| peaks(s, u)).collect();
    if all.len() < 2 {
        let verdict = if all.is_empty() { "none" } else { "single" };
        return Ok(Check {
            verdict,
            similarity: None,
        });
    }
    let mut low = f64::INFINITY;
    for (i, a) in all.iter().enumerate() {
        for b in &all[i + 1..] {
            low = low.min(entropy_similarity(&a.0, &a.1, &b.0, &b.1, tol));
        }
    }
    Ok(Check {
        verdict: if low >= min { "agree" } else { "differ" },
        similarity: Some(low),
    })
}
