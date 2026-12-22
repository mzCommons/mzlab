//! `/api/scan` and `/api/scanavg` of PROFILE scans (the MS2 panel of a DDA file, the library search and the export of one scan) give the peaks and, apart, the
//! line, the same ones `/api/spectrum` gives for that scan or window; a centroid scan keeps its own peaks. Invented numbers.
#![allow(clippy::unwrap_used)]

use mzlab_core::idxread::Index;
use mzlab_core::json::{parse, Value};
use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};
use mzlab_core::routes::{Query, Routes};

const RT: f64 = 0.05;

fn bell(t: f64, half: f64) -> f64 {
    (-(t / half).powi(2)).exp()
}

/// 30 scans, each survey followed by two MS2 of one ion: points every `step` around m/z 120.05 and 200.1, a bell of half width `half` on each.
fn file(filter: &str, step: f64, half: f64, profile: bool) -> Vec<u8> {
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_spectra(30).unwrap();
    let mz: Vec<f64> = [120.05, 200.1]
        .iter()
        .flat_map(|a| (-20..=20).map(move |i| a + f64::from(i) * step))
        .collect();
    for k in 0..30 {
        let ms2 = k % 3 != 0;
        let high = 1000.0 + 10.0 * k as f64;
        let intensity = mz
            .iter()
            .map(|&m| {
                (high * bell(m - 120.05, half) + 400.0 * bell(m - 200.1, half)).round() as f32
            })
            .collect();
        w.spectrum(&Spectrum {
            index: k,
            id: format!("controllerType=0 controllerNumber=1 scan={}", k + 1),
            level: if ms2 { 2 } else { 1 },
            rt: RT * k as f64,
            polarity: 1,
            profile,
            filter: filter.replace("MS", if ms2 { "ms2 300.2000@hcd30.00" } else { "ms" }),
            precursor: ms2.then_some(300.2),
            mz: mz.clone(),
            intensity,
            ..Default::default()
        })
        .unwrap();
    }
    w.close_spectra().unwrap();
    w.finish().unwrap()
}

fn opened(b: &[u8]) -> Routes<Vec<u8>> {
    let mut src = b.to_vec();
    let p = mzlab_core::upload::prepare(&mut src, b.len() as u64, "p.mzML").unwrap();
    let idx = build_mzml_to_vec(&p.table, b, 64 << 20).unwrap().0;
    let n = idx.len() as u64;
    Routes::new(Index::open(idx, n).unwrap())
}

/// The answer to `path?query`: the route that has the file at hand, else the one of the index alone, as the page and the CLI ask them.
fn ask(r: &mut Routes<Vec<u8>>, b: &[u8], path: &str, query: &str) -> Value {
    let q = Query::parse(query);
    let text = match r.mzml_route(path, &q, &mut b.to_vec()).unwrap() {
        Some(t) => t,
        None => r.handle(path, &q).unwrap().unwrap(),
    };
    parse(text.as_bytes()).unwrap()
}

fn list(v: &Value, k: &str) -> Vec<f64> {
    v.get(k).map_or(Vec::new(), |a| {
        a.arr().iter().filter_map(Value::f64).collect()
    })
}

fn same(a: &Value, b: &Value, what: &str) {
    for k in ["y", "py"] {
        assert_eq!(list(a, k), list(b, k), "{what}: {k}");
    }
    // `/api/spectrum` takes a high-resolution survey from the index, which holds m/z in single precision: the fifth decimal can differ
    for k in ["mz", "pmz"] {
        let (x, z) = (list(a, k), list(b, k));
        assert_eq!(x.len(), z.len(), "{what}: {k}");
        let far = x.iter().zip(&z).find(|(p, q)| (*p - *q).abs() > 2.1e-5);
        assert!(far.is_none(), "{what}: {k} {far:?}");
    }
    assert_eq!(list(a, "mz").len(), 2, "{what}: two ions, two peaks");
    assert!(list(a, "pmz").len() > 40, "{what}: the line is kept");
}

#[test]
fn a_profile_scan_gives_its_peaks_not_its_points() {
    for (filter, step, half) in [
        ("FTMS + p ESI Full MS [100.0000-400.0000]", 0.002, 0.006),
        ("+ p ESI Q3MS [100.000-400.000]", 0.06, 0.25),
    ] {
        let b = file(filter, step, half, true);
        let mut r = opened(&b);
        for sid in 0..30 {
            let level = if sid % 3 == 0 { 1 } else { 2 };
            let rt = RT * f64::from(sid);
            let scan = ask(&mut r, &b, "/api/scan", &format!("sid={sid}"));
            let window = format!(
                "rt0={}&rt1={}&level={level}&sid={sid}",
                rt - 0.001,
                rt + 0.001
            );
            let spectrum = ask(&mut r, &b, "/api/spectrum", &window);
            same(&scan, &spectrum, &format!("{filter} scan {sid}"));
        }
        // scans 4, 5, 7 and 8 are the MS2 between 0.19 and 0.41 min
        let mean = ask(&mut r, &b, "/api/scanavg", "sids=8,4,5,7");
        let window = ask(&mut r, &b, "/api/spectrum", "rt0=0.19&rt1=0.41&level=2");
        assert_eq!(window.get("scans").and_then(Value::f64), Some(4.0));
        same(&mean, &window, &format!("{filter} mean"));
    }
}

#[test]
fn a_centroid_scan_keeps_its_own_peaks() {
    let b = file(
        "FTMS + c ESI Full MS [100.0000-400.0000]",
        0.002,
        0.006,
        false,
    );
    let mut r = opened(&b);
    let scan = ask(&mut r, &b, "/api/scan", "sid=4");
    assert_eq!(list(&scan, "mz").len(), 82);
    assert!(scan.get("pmz").is_none() && scan.get("mode").is_none());
}
