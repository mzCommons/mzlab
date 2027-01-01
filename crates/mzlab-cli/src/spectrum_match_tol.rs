//! `spectrum match FILE` without tolerances takes the ones of the site for the resolution of the file (libreria-finestra.js, `winOf`) and says them:
//! ten ppm and 0.01 Da found nothing, and said nothing, on an ion trap.

use std::path::Path;

use mzlab_core::json::{parse, Value};

use super::super::export_cmd::spectrum_of;
use super::super::At;
use crate::extract;

#[cfg(test)]
#[path = "spectrum_match_tol_tests.rs"]
mod tests;

/// The scan asked of `file` and, in `res`, whether its survey and product ions are read at high resolution.
pub(super) fn read(
    file: &Path,
    sample: Option<u32>,
    only: (Option<f64>, Option<i8>),
    at: &At,
    level: u8,
    res: &mut Option<(bool, bool)>,
) -> mzlab_core::error::Result<String> {
    extract::with_tmp("spectrum-match", |tmp| {
        let mut s = extract::open_sample(file, sample, tmp)?;
        (s.precursor, s.routes.pol) = only;
        *res = Some(mzlab_core::iteminfo::levels_hr(&s.routes.idx.scans));
        spectrum_of(&mut s, at, level)
    })
}

/// `set` with `tol`, `tol_unit` and `frag_da` added where `--set` names none of them, and the note for stderr. `res` = (survey, product ions) are high
/// resolution; `None` (a `--spectrum` document) and an EI search keep the defaults of the engine.
pub(super) fn of_file(
    mut set: Vec<(String, String)>,
    res: Option<(bool, bool)>,
    spectrum: &mzlab_core::error::Result<String>,
    warn: &mut String,
) -> Vec<(String, String)> {
    let named = |set: &[(String, String)], names: [&str; 2]| {
        set.iter().any(|(k, _)| names.contains(&k.as_str()))
    };
    let (Some((survey, product)), Ok(doc)) = (res, spectrum) else {
        return set;
    };
    if set.iter().any(|(k, x)| k == "ei" && x == "true") {
        return set;
    }
    let mut said = Vec::new();
    if !named(&set, ["tol", "tol_unit"]) {
        let (v, unit) = if survey || product {
            ("5", "ppm")
        } else {
            ("0.5", "da")
        };
        said.push(format!(
            "precursor {v} {}",
            if unit == "da" { "Da" } else { unit }
        ));
        set.push(("tol".into(), v.into()));
        set.push(("tol_unit".into(), unit.into()));
    }
    if !named(&set, ["frag_da", "frag_ppm"]) {
        let v = if product {
            let doc = parse(doc.as_bytes()).ok();
            let top = doc.as_ref().and_then(|d| d.get("mz")).map_or(0.0, |m| {
                m.arr().iter().filter_map(Value::f64).fold(0.0, f64::max)
            });
            // four decimals, as the window of the site
            ((10e-6 * top * 1e4).round() / 1e4).max(0.005)
        } else {
            0.5
        };
        said.push(format!("fragments {v} Da"));
        set.push(("frag_da".into(), v.to_string()));
    }
    if !said.is_empty() {
        warn.push_str(&format!(
            "note: tolerances from the resolution of the file: {} (--set tol, tol_unit, frag_da to change)\n",
            said.join(", ")
        ));
    }
    set
}
