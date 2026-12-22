//! The SIRIUS `.ms` of the features of a table given as data (`{"features": [...]}`, the mzFinder table export): each block is `specwrite::sirius_feature`, the writer of the
//! Flow feature-table export, so the two tables give the same lines. A feature is `{id, mz, rt (min), polarity, charge?, ms2: {prec, mz, it}, ms1?: {mz, it}}`; one without MS2 peaks
//! or mass is left out and counted. The ionisation is the one of polarity and charge (`specwrite::proton_ion`), as in the table writer, and the document says so.

use super::text::charge_note;
use super::{adduct_for, bad, num_of, pairs, text_of, Note, Spec, Written};
use mzlab_core::error::Result;
use mzlab_core::json::Value;
use mzlab_core::specwrite::{is_multiply_charged, sirius_feature, SiriusFeature, SIRIUS_HEADER};

fn peaks_in(v: Option<&Value>) -> Vec<(f64, f64)> {
    match v {
        Some(m) if !m.is_null() => pairs(
            m.get("mz").unwrap_or(&Value::Null),
            m.get("it").unwrap_or(&Value::Null),
        ),
        _ => Vec::new(),
    }
}

/// `feature_<id>`: the name of the table writer; a `:` or a blank of the id becomes `_`.
fn name_of(id: &str) -> String {
    let id = id.split_whitespace().collect::<Vec<_>>().join("_");
    format!("feature_{}", id.replace(':', "_"))
}

pub(crate) fn sirius(features: &Value) -> Result<Written> {
    let mut out = format!("{SIRIUS_HEADER}\n");
    let (mut warnings, mut adduct, mut n, mut skipped, mut unread) = (Vec::new(), None, 0, 0, 0);
    let mut said: Vec<String> = Vec::new();
    for f in features.arr() {
        let id = text_of(f.get("id")).ok_or_else(|| bad("the id of a feature"))?;
        let ms2v = f.get("ms2");
        let ms2 = peaks_in(ms2v);
        let prec = ms2v
            .and_then(|m| num_of(m.get("prec")))
            .filter(|p| *p > 0.0);
        let mass = prec.or_else(|| num_of(f.get("mz"))).unwrap_or(0.0);
        if ms2.is_empty() || mass <= 0.0 {
            skipped += 1;
            continue;
        }
        let polarity = num_of(f.get("polarity")).map_or(1, |p| if p < 0.0 { -1 } else { 1 });
        let spec = Spec {
            polarity,
            charge: num_of(f.get("charge")).unwrap_or(1.0) as i64,
            ..Spec::default()
        };
        // the ion of the polarity and charge, said once each
        let mut w = Vec::new();
        let a = adduct_for(&spec, None, &mut w);
        if !said.contains(&a.0) {
            said.push(a.0.clone());
            warnings.extend(w);
        }
        sirius_feature(
            &mut out,
            &SiriusFeature {
                name: &name_of(&id),
                mass,
                ion: &a.0,
                rt_min: num_of(f.get("rt")),
                ms1: &peaks_in(f.get("ms1")),
                ms2: &ms2,
            },
        );
        unread += usize::from(is_multiply_charged(&a.0));
        adduct = Some(a);
        n += 1;
    }
    warnings.extend(charge_note(unread));
    if skipped > 0 {
        warnings.push(Note(
            "warn.export.skipped",
            vec![("n", skipped.to_string())],
        ));
    }
    Ok(Written {
        text: Some(out),
        errors: Vec::new(),
        warnings,
        adduct,
        n,
    })
}
