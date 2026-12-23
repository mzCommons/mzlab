//! EMS and EPI scans written the way the instrument writes them (counts x 1000 / step time in ms x reference / fill time) with a known count: the
//! ion scale of `raw xic` and `trace xic` gives that count for a fixed and for a dynamic fill time, whatever `fill_ms` the caller states.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::idxread::Index;
use crate::json::{parse, Value};
use crate::mzml::Spectrum;
use crate::mzmlwrite::{Header, MzmlWriter, SpectrumExtra};
use crate::routes::{Query, Routes};

/// Cps of one ion in a scan filled for `REF`: a mass step of 0.08 ms.
const S: f64 = 12_500.0;
const REF: f64 = 20.0;
/// The times of a dynamic fill; the longest gives the smallest cps per ion.
const DYNAMIC: [f64; 5] = [20.0, 7.3917, 0.5, 133.3333, 41.07];

/// Ions at m/z 250.3 in scan `i`: a peak of 45 ions over five scans.
fn ions(i: usize) -> f64 {
    [5.0, 10.0, 15.0, 10.0, 5.0]
        .get(i.wrapping_sub(85))
        .copied()
        .unwrap_or(0.0)
}

/// 200 scans of `level` every 0.02 min, filled for `fill(i)` ms (`None`: the file does not say, the scan is scaled for `REF`).
fn file(level: u8, fill: impl Fn(usize) -> Option<f64>) -> Vec<u8> {
    let head = Header {
        run: "r".into(),
        ..Default::default()
    };
    let mut w = MzmlWriter::new(Vec::new(), &head).unwrap();
    w.open_spectra(200).unwrap();
    for i in 0..200 {
        let t = fill(i);
        let cps = |n: f64| (n * S * REF / t.unwrap_or(REF)) as f32;
        let s = Spectrum {
            index: i,
            id: format!("scan={}", i + 1),
            level,
            rt: 1.0 + i as f64 * 0.02,
            polarity: 1,
            precursor: (level > 1).then_some(400.0),
            mz: vec![150.3, 190.1, 250.3],
            intensity: vec![
                cps((1 + i % 3) as f64),
                cps((2 + i % 5) as f64),
                cps(ions(i)),
            ],
            ..Default::default()
        };
        let extra = SpectrumExtra {
            fill_ms: t,
            ..Default::default()
        };
        w.spectrum_with(&s, &extra).unwrap();
    }
    w.close_spectra().unwrap();
    let b = w.finish().unwrap();
    let mut src = b.clone();
    let p = crate::upload::prepare(&mut src, b.len() as u64, "r.mzML").unwrap();
    crate::mzidx::build_mzml_to_vec(&p.table, &b, 64 << 20)
        .unwrap()
        .0
}

fn routes(idx: Vec<u8>) -> Routes<Vec<u8>> {
    let n = idx.len() as u64;
    Routes::new(Index::open(idx, n).unwrap())
}

fn ask(idx: &[u8], path: &str, q: &str) -> Value {
    let mut r = routes(idx.to_vec());
    let t = crate::rawinfo::handle(&mut r, path, &Query::parse(q))
        .unwrap()
        .unwrap();
    parse(t.as_bytes()).unwrap()
}

fn num(v: &Value, k: &str) -> f64 {
    v.get(k).unwrap().f64().unwrap()
}

fn evidence(v: &Value) -> String {
    let c = v.get("ion_scale_choice").unwrap();
    c.get("evidence").unwrap().str().unwrap().to_string()
}

#[test]
fn a_known_count_comes_back_with_a_fixed_and_a_dynamic_fill_time() {
    let dynamic = |i: usize| Some(DYNAMIC[i % 5]);
    for (kind, level) in [("ems", 1u8), ("epi", 2)] {
        for (idx, changes) in [
            (file(level, |_| Some(REF)), false),
            (file(level, |_| None), false),
            (file(level, dynamic), true),
        ] {
            let mut same: Option<(Value, Value)> = None;
            for fill in ["", "&fill_ms=20", "&fill_ms=3"] {
                let what = format!("{kind} {changes} {fill}");
                let q = format!("ions=1&scan_type={kind}&ms_level={level}{fill}");
                let v = ask(&idx, "/api/rawxic", &format!("mz=250.3&rt=2.5,3.0&{q}"));
                let row = v.get("rows").unwrap().arr()[0].clone();
                assert!(
                    (num(&row, "ions_net") - 45.0).abs() < 0.1,
                    "{what}: {row:?}"
                );
                let scale = v.get("ion_scale").unwrap().clone();
                assert_eq!(scale.get("fill_ref_ms").is_some(), changes, "{what}");
                assert_eq!(scale.get("field").unwrap().str(), Some("ion_quantum"));
                assert!(evidence(&v).contains("a fill_ms given does not change the ions"));

                let t = ask(&idx, "/api/xicions", &format!("mz=250.3&tol=0.5&{q}"));
                assert_eq!(t.get("ion_scale"), Some(&scale), "{what}");
                let got = t.get("traces").unwrap().arr()[0].get("ions").unwrap().arr();
                assert_eq!(got.len(), 200);
                for (i, x) in got.iter().enumerate() {
                    let x = x.f64().unwrap();
                    assert!(
                        (x - ions(i)).abs() < 0.01 * ions(i).max(1.0),
                        "{what} {i}: {x}"
                    );
                }
                match &same {
                    None => same = Some((row, scale)),
                    Some((r, s)) => assert!(*r == row && *s == scale, "{what}"),
                }
            }
        }
    }
}

/// The filter of `smooth` runs along ions, not along intensities that are worth a different number of ions in each scan.
#[test]
fn a_smoothed_trace_is_the_filter_of_the_ions() {
    let q = "mz=250.3&tol=0.5&ions=1&scan_type=ems&smooth=3";
    let ions_of = |idx: Vec<u8>| -> Vec<f64> {
        let v = ask(&idx, "/api/xicions", q);
        let t = v.get("traces").unwrap().arr()[0].get("ions").unwrap();
        t.arr().iter().map(|x| x.f64().unwrap()).collect()
    };
    let fixed = ions_of(file(1, |_| Some(REF)));
    let dynamic = ions_of(file(1, |i| Some(DYNAMIC[i % 5])));
    assert!(fixed[87] > 0.0);
    for (a, b) in fixed.iter().zip(&dynamic) {
        assert!((a - b).abs() < 0.05, "{a} {b}");
    }
}

/// The time of a mass step can be stated: the scan time shared by the steps of the range, as for a Q1 scan.
#[test]
fn the_step_time_of_a_trap_scan_can_be_stated() {
    // 500 Da in steps of 0.08 Da at 1000 Da/s: 0.08 ms a step
    let q =
        "mz=250.3&rt=2.5,3.0&ions=1&scan_type=ems&scan_s=0.5&step_da=0.08&mass_lo=100&mass_hi=600";
    let v = ask(&file(1, |_| Some(REF)), "/api/rawxic", q);
    let s = v.get("ion_scale").unwrap();
    assert_eq!(s.get("source").unwrap().str(), Some("method"));
    assert_eq!(s.get("agree"), Some(&Value::Bool(true)));
    assert_eq!(num(&v.get("rows").unwrap().arr()[0], "ions_net"), 45.0);
}

/// Times that change and scans without one: no count rather than a wrong one. An answer with one factor for the file gives none either, and says why.
#[test]
fn no_ions_are_given_where_the_count_is_not_known() {
    let some = file(1, |i| (i % 7 > 0).then(|| DYNAMIC[i % 5]));
    let v = ask(
        &some,
        "/api/rawxic",
        "mz=250.3&rt=2.5,3.0&ions=1&scan_type=ems",
    );
    assert_eq!(v.get("ion_scale"), Some(&Value::Null));
    assert!(evidence(&v).starts_with("none: "));

    let ask = (Some(crate::ionscale::ScanKind::Ems), Default::default());
    let mut r = routes(file(1, |i| Some(DYNAMIC[i % 5])));
    let s = r.file_ion_scale(&ask, 1).unwrap();
    assert!(s.varies && s.factor.is_none());
    assert!(
        s.members().contains("their fill time changes"),
        "{}",
        s.members()
    );
    let mut r = routes(file(1, |_| Some(REF)));
    let s = r.file_ion_scale(&ask, 1).unwrap();
    assert!(!s.varies && (s.factor.unwrap().seconds * S - 1.0).abs() < 1e-6);
}
