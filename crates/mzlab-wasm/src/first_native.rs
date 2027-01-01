//! Reuse the open sample's scan table. Never reopen members or substitute MS2
//! intensity for a missing survey trace. The peaks of one scan are read (`counted`).
use js_sys::{Float64Array, Function};
use mzlab_core::readers::{self, Format, Reader, ScanEntry};
use wasm_bindgen::JsValue;

// At most 4 MiB of paired doubles per copy. Larger runs keep the regular path.
const MAX_SURVEYS: usize = 262_144;
// 16 MB of points at most: a profile scan of a Q-TOF can hold several hundred thousand.
const MAX_POINTS: usize = 1_000_000;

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

pub(crate) struct Apex {
    pub(crate) k: usize,
    pub(crate) entry: ScanEntry,
}

impl Apex {
    fn select(rows: &[ScanEntry]) -> Option<Self> {
        let mut best = 0.;
        let mut apex = None;
        for (k, row) in rows.iter().enumerate() {
            if row.livello == 1 && row.tic > best {
                best = row.tic;
                apex = Some((k, row));
            }
        }
        let (k, entry) = apex?;
        if entry.id.len() + entry.filtro.len() > 65536 {
            return None;
        }
        Some(Self {
            k,
            entry: entry.clone(),
        })
    }

    pub(crate) fn packet(&self, s: &mzlab_core::mzml::Spectrum, n: usize) -> Option<Vec<u8>> {
        let len = s.mz.len();
        if s.level != 1
            || !(1..=MAX_POINTS).contains(&len)
            || s.wide.as_ref().map_or(s.intensity.len(), Vec::len) != len
            || s.mz
                .iter()
                .enumerate()
                .any(|(i, x)| !x.is_finite() || !s.intensity_f64(i).is_finite())
        {
            return None;
        }
        Some(mzlab_core::early_scan::bytes_of(&self.entry, self.k, n, s))
    }
}

pub(super) fn preview(reader: &mut dyn Reader, c: usize, phase: &Function) -> Option<Apex> {
    // Thermo already publishes its trace during the copy, with random access.
    if reader.format() == Format::ThermoRaw {
        return None;
    }
    // the survey trace and its apex: no TIC of a product scan is read
    let rows = reader.index_rows(c).ok()?;
    let (rt, tic) = trace(rows)?;
    let _ = phase.call3(
        &JsValue::NULL,
        &0.into(),
        &Float64Array::from(rt.as_slice()),
        &Float64Array::from(tic.as_slice()),
    );
    Apex::select(rows)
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
    fn first_tied_apex_uses_physical_row_and_bounded_survey() {
        let rows = [row(0.1, 2, 100.), row(0.2, 1, 7.), row(0.3, 1, 7.)];
        let apex = Apex::select(&rows).unwrap();
        assert_eq!(apex.k, 1);
        let mut s = mzlab_core::mzml::Spectrum {
            level: 1,
            mz: vec![111.],
            wide: Some(vec![2.]),
            ..Default::default()
        };
        let packet = apex.packet(&s, 3).unwrap();
        assert!(packet.ends_with(&2f64.to_le_bytes()));
        s.level = 2;
        assert!(apex.packet(&s, 3).is_none());
        s.level = 1;
        s.wide = None;
        assert!(apex.packet(&s, 3).is_none());
        s.intensity.push(f32::NAN);
        assert!(apex.packet(&s, 3).is_none());
        // a large profile scan is shown, one past the bound is left to the index
        for (n, shown) in [(400_000, true), (MAX_POINTS + 1, false)] {
            s.mz = vec![111.; n];
            s.intensity = vec![1.; n];
            assert_eq!(apex.packet(&s, 3).is_some(), shown, "{n}");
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
