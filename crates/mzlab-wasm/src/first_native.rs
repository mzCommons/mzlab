//! Reuse the open sample's scan table. Never reopen members, read peaks or
//! substitute MS2 intensity for a missing survey trace.
use js_sys::{Float64Array, Function};
use mzlab_core::readers::{self, Format, Reader, ScanEntry};
use wasm_bindgen::JsValue;

// At most 4 MiB of paired doubles per copy. Larger runs keep the regular path.
const MAX_SURVEYS: usize = 262_144;

fn trace(rows: &[ScanEntry]) -> Option<(Vec<f64>, Vec<f64>)> {
    let mut last = f64::NEG_INFINITY;
    let mut positive = false;
    let mut n = 0;
    for row in rows.iter().filter(|r| r.livello == 1) {
        n += 1;
        if n > MAX_SURVEYS
            || !row.rt.is_finite()
            || row.rt < last
            || !row.tic.is_finite()
            || row.tic < 0.0
        {
            return None;
        }
        last = row.rt;
        positive |= row.tic > 0.0;
    }
    (n >= 2 && positive).then(|| readers::tic_ms1(rows))
}

pub(super) fn preview(reader: &mut dyn Reader, c: usize, phase: &Function) {
    // Thermo already publishes its trace during the copy, with random access.
    if reader.format() == Format::ThermoRaw {
        return;
    }
    let Some((rt, tic)) = reader.index(c).ok().and_then(trace) else {
        return;
    };
    let _ = phase.call3(
        &JsValue::NULL,
        &0.into(),
        &Float64Array::from(rt.as_slice()),
        &Float64Array::from(tic.as_slice()),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(rt: f64, livello: u8, tic: f64) -> ScanEntry {
        ScanEntry {
            id: String::new(),
            rt,
            livello,
            polarita: 1,
            tic,
            base_peak: None,
            filtro: String::new(),
            precursore: None,
            position: None,
        }
    }

    #[test]
    fn only_observed_surveys_in_scan_order() {
        let rows = [row(0.1, 1, 1.), row(0.2, 2, 100.), row(0.3, 1, 2.)];
        assert_eq!(trace(&rows), Some((vec![0.1, 0.3], vec![1., 2.])));
        assert!(trace(&rows[..2]).is_none());
        assert!(trace(&[row(1., 2, 1.), row(2., 2, 1.)]).is_none());
        assert!(trace(&[row(1., 1, 0.), row(2., 1, 0.)]).is_none());
        assert!(trace(&[row(1., 1, 1.), row(0., 1, 1.)]).is_none());
        assert!(trace(&[row(1., 1, 1.), row(2., 1, f64::NAN)]).is_none());
    }
}
