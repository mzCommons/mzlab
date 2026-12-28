//! `/api/ionimage` on invented rasters: pixels with gaps, two scans in one pixel, a stage in mm, the total ion current and what is refused.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use super::csv;
use crate::idxread::Index;
use crate::json::{decode_f32, parse, Value};
use crate::mzml::Spectrum;
use crate::mzmlwrite::{Header, MzmlWriter, SpectrumExtra};
use crate::routes::{Query, Routes};
use crate::scantable::{place, PIXEL, STAGE};

/// Scans with two ions, 200.1 (`ion`) and 300.2 (100 each), each at its place; no place for `None`.
fn routes(names: [&str; 2], scans: &[(Option<(f64, f64)>, f32)]) -> Routes<Vec<u8>> {
    let head = Header {
        run: "r".into(),
        ..Default::default()
    };
    let mut w = MzmlWriter::new(Vec::new(), &head).unwrap();
    w.open_spectra(scans.len()).unwrap();
    for (i, (at, ion)) in scans.iter().enumerate() {
        let s = Spectrum {
            index: i,
            id: format!("scan={}", i + 1),
            level: 1,
            rt: 0.02 * (i + 1) as f64,
            polarity: 1,
            mz: vec![200.1, 300.2],
            intensity: vec![*ion, 100.0],
            ..Default::default()
        };
        let extra = SpectrumExtra {
            params: at.map_or(Vec::new(), |(x, y)| place(names, x, y).to_vec()),
            ..Default::default()
        };
        w.spectrum_with(&s, &extra).unwrap();
    }
    w.close_spectra().unwrap();
    let b = w.finish().unwrap();
    let p = crate::upload::prepare(&mut b.clone(), b.len() as u64, "r.mzML").unwrap();
    let idx = crate::mzidx::build_mzml_to_vec(&p.table, &b, 64 << 20)
        .unwrap()
        .0;
    let n = idx.len() as u64;
    Routes::new(Index::open(idx, n).unwrap())
}

fn text(r: &mut Routes<Vec<u8>>, q: &str) -> String {
    r.ion_image_route(&Query::parse(q)).unwrap().unwrap()
}

fn cells(v: &Value, k: &str) -> Vec<f32> {
    decode_f32(v.get(k).unwrap().str().unwrap()).unwrap()
}

fn axis(v: &Value, k: &str) -> [f64; 3] {
    ["n", "from", "step"].map(|m| v.get(k).unwrap().get(m).unwrap().f64().unwrap())
}

#[test]
fn every_scan_is_at_its_pixel_and_a_hole_is_no_value() {
    let scans = [
        (Some((3.0, 7.0)), 10.0),
        (Some((5.0, 7.0)), 20.0),
        (None, 999.0),
        // two scans of one pixel: their mean
        (Some((3.0, 8.0)), 30.0),
        (Some((3.0, 8.0)), 50.0),
    ];
    let mut r = routes(PIXEL, &scans);
    let t = text(&mut r, "mz=200.1&ppm=20");
    let v = parse(t.as_bytes()).unwrap();
    // every second pixel along x: the step is 2, no empty columns
    assert_eq!(axis(&v, "x"), [2.0, 3.0, 2.0]);
    assert_eq!(axis(&v, "y"), [2.0, 7.0, 1.0]);
    let d = cells(&v, "data");
    assert_eq!(d[..3], [10.0, 20.0, 40.0]);
    assert!(d[3].is_nan());
    assert_eq!(cells(&v, "scan"), [0.0, 1.0, 3.0, -1.0]);
    let n = |k: &str| v.get(k).unwrap().f64().unwrap();
    assert_eq!((n("scans"), n("pixels"), n("max")), (4.0, 3.0, 40.0));
    assert_eq!(
        csv(&t).unwrap(),
        "x,y,intensity,scan\n3,7,10,0\n5,7,20,1\n3,8,40,3\n"
    );
}

#[test]
fn without_an_ion_it_is_the_total_and_with_the_norm_a_share_of_it() {
    let mut r = routes(
        PIXEL,
        &[(Some((1.0, 1.0)), 100.0), (Some((2.0, 1.0)), 300.0)],
    );
    let tic = parse(text(&mut r, "").as_bytes()).unwrap();
    assert_eq!(cells(&tic, "data"), [200.0, 400.0]);
    assert!(matches!(tic.get("mz"), Some(Value::Null)));
    let share = parse(text(&mut r, "mz=200.1&norm=tic").as_bytes()).unwrap();
    assert_eq!(cells(&share, "data"), [0.5, 0.75]);
    let nothing = parse(text(&mut r, "mz=250&tol=0.1").as_bytes()).unwrap();
    assert_eq!(cells(&nothing, "data"), [0.0, 0.0]);
}

/// A stage moves in mm: the pixel is the usual move along a line, the pitch of the lines is the other one.
#[test]
fn the_step_of_a_stage_is_its_usual_move() {
    let mut scans = Vec::new();
    for line in 0..3 {
        for i in 0..5 {
            let at = (10.0 + 0.05 * f64::from(i), 2.0 + 0.1 * f64::from(line));
            scans.push((Some(at), (line * 5 + i) as f32));
        }
    }
    let mut r = routes(STAGE, &scans);
    let v = parse(text(&mut r, "mz=200.1").as_bytes()).unwrap();
    assert_eq!(v.get("unit").unwrap().str(), Some("mm"));
    let (x, y) = (axis(&v, "x"), axis(&v, "y"));
    assert_eq!((x[0], y[0]), (5.0, 3.0));
    assert!((x[2] - 0.05).abs() < 1e-5 && (y[2] - 0.1).abs() < 1e-5);
    let want: Vec<f32> = (0..15).map(|i| i as f32).collect();
    assert_eq!(cells(&v, "data"), want);
}

#[test]
fn a_file_without_places_and_a_bad_request_are_refused() {
    let mut plain = routes(PIXEL, &[(None, 1.0)]);
    let key =
        |r: &mut Routes<Vec<u8>>, q: &str| r.ion_image_route(&Query::parse(q)).unwrap_err().key;
    assert_eq!(key(&mut plain, "mz=200.1"), "err.image.none");
    let mut r = routes(PIXEL, &[(Some((1.0, 1.0)), 1.0)]);
    for q in ["mz=0", "mz=200&tol=-1", "norm=x"] {
        assert_eq!(key(&mut r, q), "err.request.badValue", "{q}");
    }
    assert_eq!(key(&mut r, "level=2"), "err.dad.msNoLevel");
}
