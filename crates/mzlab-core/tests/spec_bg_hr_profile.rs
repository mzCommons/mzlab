//! A background taken off a high-resolution PROFILE spectrum: the lines are the peaks of the plain spectrum, matched by their exact m/z, so an ion of the
//! background with the same nominal mass leaves the ion of the sample alone. Numbers invented.

use mzlab_core::idxread::Index;
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};
use mzlab_core::routes::{Query, Routes};
use mzlab_core::specdiff::spectrum_diff;
use mzlab_core::{mzidx, upload};
use serde_json::Value;

/// The points of peaks 12 mDa wide on a grid whose spacing grows with m/z, as a TOF writes them.
fn profile(ions: &[(f64, f64)]) -> (Vec<f64>, Vec<f32>) {
    let (mut mz, mut y) = (Vec::new(), Vec::new());
    for &(m, h) in ions {
        let step = 0.0025 * (m / 200.0_f64).sqrt();
        for i in -8..=8 {
            let d = step * f64::from(i);
            mz.push(m + d);
            y.push((h * (-0.5 * (d / 0.005_f64).powi(2)).exp()).round() as f32);
        }
    }
    (mz, y)
}

/// Minutes 0-3: the background. Minutes 4-7: the same ions and one of the sample, 50 mDa from the one at 300.1.
fn run() -> Routes<Vec<u8>> {
    let part = |kind: &str, acc: &str, name: &str| (kind.into(), acc.into(), name.into());
    let header = Header {
        components: vec![
            part("source", "MS:1000073", "electrospray ionization"),
            part("analyzer", "MS:1000084", "time-of-flight"),
        ],
        ..Default::default()
    };
    let mut w = MzmlWriter::new(Vec::new(), &header).unwrap();
    w.open_spectra(8).unwrap();
    for k in 0..8usize {
        let mut ions = vec![(200.05, 5000.0), (300.1, 40000.0), (800.4, 9000.0)];
        if k >= 4 {
            ions.insert(2, (300.15, 20000.0));
        }
        let (mz, intensity) = profile(&ions);
        w.spectrum(&Spectrum {
            index: k,
            id: format!("scan={}", k + 1),
            level: 1,
            rt: k as f64,
            polarity: 1,
            profile: true,
            mz,
            intensity,
            ..Default::default()
        })
        .unwrap();
    }
    w.close_spectra().unwrap();
    let mut bytes = w.finish().unwrap();
    let len = bytes.len() as u64;
    let p = upload::prepare(&mut bytes, len, "t.mzML").unwrap();
    let (idx, _) = mzidx::build_mzml_to_vec(&p.table, &bytes, 64 << 20).unwrap();
    let len = idx.len() as u64;
    let mut r = Routes::new(Index::open(idx, len).unwrap());
    // the survey section is single precision: the step of its grid comes from the mzML
    r.prime_steps(&mut bytes).unwrap();
    r
}

fn minus(r: &mut Routes<Vec<u8>>, more: &str) -> (Vec<(i64, i64)>, Value) {
    let q = Query::parse(&format!(
        "?k=0&rt0=4&rt1=7&level=1&bgk=0&bgrt0=0&bgrt1=3&bgev=1{more}"
    ));
    let req = r.diff_request(&q).unwrap().unwrap();
    let v: Value = serde_json::from_str(&spectrum_diff(r, None, &req).unwrap().unwrap()).unwrap();
    let of = |k: &str, by: f64| -> Vec<i64> {
        let a = v[k].as_array().unwrap();
        a.iter()
            .map(|x| (x.as_f64().unwrap() * by).round() as i64)
            .collect()
    };
    (of("mz", 1000.0).into_iter().zip(of("y", 1.0)).collect(), v)
}

#[test]
fn a_background_ion_of_the_same_nominal_mass_leaves_the_ion_of_the_sample() {
    let mut r = run();
    let (rows, v) = minus(&mut r, "");
    assert_eq!(rows, [(300150, 20000)]);
    assert_eq!(v["bg"]["match"], "ppm", "{v}");
    // half of the background leaves half of its ions, each at its own m/z
    let (rows, _) = minus(&mut r, "&bgf=0.5");
    assert_eq!(
        rows,
        [
            (200050, 2500),
            (300100, 20000),
            (300150, 20000),
            (800400, 4500)
        ]
    );
}

#[test]
fn high_resolution_switched_off_compares_nominal_masses() {
    let mut r = run();
    let (rows, v) = minus(&mut r, "&hr=0&bgclip=0");
    assert_eq!(v["bg"]["match"], "nominal", "{v}");
    assert!(rows.is_empty(), "{rows:?}");
}
