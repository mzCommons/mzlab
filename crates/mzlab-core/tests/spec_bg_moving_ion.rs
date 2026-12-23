//! At unit resolution the centroid of one ion moves between scans by more than a 0.1 Da cell. A mean spectrum with a background taken off keeps the
//! whole ion, as the plain mean does, and an equal background takes the whole ion off. Numbers invented.

use mzlab_core::idxread::Index;
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};
use mzlab_core::routes::{Query, Routes};
use mzlab_core::specdiff::spectrum_diff;
use mzlab_core::{mzidx, upload};
use serde_json::Value;

fn index_of(bytes: &[u8]) -> Index<Vec<u8>> {
    let mut src = bytes.to_vec();
    let p = upload::prepare(&mut src, bytes.len() as u64, "t.mzML").unwrap();
    let (idx, _) = mzidx::build_mzml_to_vec(&p.table, bytes, 64 << 20).unwrap();
    let len = idx.len() as u64;
    Index::open(idx, len).unwrap()
}

/// Minutes 0-3: only an ion at 80. Minutes 4-7: an ion that wanders around 142.2 and one that stays at 73.1. Minutes 8-11: the same scans again.
fn wandering() -> Vec<u8> {
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_spectra(12).unwrap();
    for k in 0..12usize {
        let (mz, intensity) = match k {
            0..4 => (vec![80.0], vec![40.0]),
            _ => (
                vec![73.1, [142.14, 142.26, 142.18, 142.31][k % 4], 210.4],
                vec![600.0, 1000.0, 20.0],
            ),
        };
        w.spectrum(&Spectrum {
            index: k,
            id: format!("scan={}", k + 1),
            level: 1,
            rt: k as f64,
            polarity: 1,
            mz,
            intensity,
            ..Default::default()
        })
        .unwrap();
    }
    w.close_spectra().unwrap();
    w.finish().unwrap()
}

fn lines(text: &str) -> Vec<(f64, f64)> {
    let v: Value = serde_json::from_str(text).unwrap();
    let of = |k: &str| -> Vec<f64> {
        let a = v[k].as_array().unwrap();
        a.iter().map(|x| x.as_f64().unwrap()).collect()
    };
    of("mz").into_iter().zip(of("y")).collect()
}

fn minus(r: &mut Routes<Vec<u8>>, bg: &str) -> Vec<(f64, f64)> {
    let q = Query::parse(&format!("?k=0&rt0=4&rt1=7&level=1&bgk=0&{bg}"));
    let req = r.diff_request(&q).unwrap().unwrap();
    lines(&spectrum_diff(r, None, &req).unwrap().unwrap())
}

#[test]
fn a_moving_ion_keeps_its_whole_intensity() {
    let mut r = Routes::new(index_of(&wandering()));
    let plain = r.handle("/api/spectrum", &Query::parse("?k=0&rt0=4&rt1=7&level=1"));
    let plain = lines(&plain.unwrap().unwrap());
    assert_eq!(plain, [(73.1, 600.0), (142.222, 1000.0), (210.4, 20.0)]);
    let round = |v: Vec<(f64, f64)>| -> Vec<(f64, f64)> {
        let three = |m: f64| (m * 1000.0).round_ties_even() / 1000.0;
        v.into_iter().map(|(m, y)| (three(m), y)).collect()
    };
    // a background without these ions changes nothing
    assert_eq!(round(minus(&mut r, "bgrt0=0&bgrt1=3")), plain);
    // the same ions in the background leave nothing, half of them leave half
    assert_eq!(minus(&mut r, "bgrt0=8&bgrt1=11"), []);
    let half: Vec<f64> = minus(&mut r, "bgrt0=8&bgrt1=11&bgf=0.5")
        .iter()
        .map(|l| l.1)
        .collect();
    assert_eq!(half, [300.0, 500.0, 10.0]);
    // two background windows, one empty: the mean of all their scans
    let two = minus(&mut r, "bgrt0=0&bgrt1=3&bgrt2=8&bgrt3=11");
    let two: Vec<f64> = two.iter().map(|l| l.1).collect();
    assert_eq!(two, [300.0, 500.0, 10.0]);
}
