//! `/api/specions` on synthetic infusions: one row per ion with its mean, the scans that hold it, its spread, its charge and its isotopes.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::idxread::Index;
use crate::json::{parse, Value};
use crate::mzml::Spectrum;
use crate::mzmlwrite::{Header, MzmlWriter};
use crate::routes::{Query, Routes};

const SCANS: usize = 40;

/// An infusion of `SCANS` survey scans, one every 0.02 min, with the points `of` gives for each.
fn routes(filter: &str, profile: bool, of: impl Fn(usize) -> Vec<(f64, f64)>) -> Routes<Vec<u8>> {
    let mut w = MzmlWriter::new(
        Vec::new(),
        &Header {
            run: "r".into(),
            ..Default::default()
        },
    )
    .unwrap();
    w.open_spectra(SCANS).unwrap();
    for i in 0..SCANS {
        let (mz, y): (Vec<f64>, Vec<f64>) = of(i).into_iter().unzip();
        let s = Spectrum {
            index: i,
            id: format!("scan={}", i + 1),
            level: 1,
            rt: 0.02 * (i + 1) as f64,
            polarity: 1,
            profile,
            filter: filter.into(),
            mz,
            intensity: y.iter().map(|v| *v as f32).collect(),
            ..Default::default()
        };
        w.spectrum(&s).unwrap();
    }
    w.close_spectra().unwrap();
    let b = w.finish().unwrap();
    let mut src = b.clone();
    let p = crate::upload::prepare(&mut src, b.len() as u64, "r.mzML").unwrap();
    let idx = crate::mzidx::build_mzml_to_vec(&p.table, &b, 64 << 20)
        .unwrap()
        .0;
    let n = idx.len() as u64;
    Routes::new(Index::open(idx, n).unwrap())
}

fn ask(r: &mut Routes<Vec<u8>>, q: &str) -> Value {
    parse(
        r.spec_ions_route(&Query::parse(q))
            .unwrap()
            .unwrap()
            .as_bytes(),
    )
    .unwrap()
}

fn num(v: &Value, k: &str) -> Option<f64> {
    v.get(k).and_then(Value::f64)
}

const FT: &str = "FTMS + c ESI Full ms [100.00-900.00]";

#[test]
fn an_ion_that_moves_by_two_ppm_is_one_row_and_a_rare_one_says_in_how_many_scans_it_is() {
    let mut r = routes(FT, false, |i| {
        let shift = 1.0 + (i % 5) as f64 * 0.5e-6;
        let mut v = vec![(300.1 * shift, 1000.0), (301.10336 * shift, 150.0)];
        if i % 2 == 0 {
            v.push((450.2, 80.0));
        }
        // charge 2: isotopes half a unit apart
        v.extend([(600.3, 400.0), (600.80168, 260.0)]);
        v
    });
    let v = ask(&mut r, "level=1");
    let ions = v.get("ions").unwrap().arr();
    assert_eq!((num(&v, "scans"), ions.len()), (Some(40.0), 5), "{ions:?}");
    let (main, iso, rare, two) = (&ions[0], &ions[1], &ions[2], &ions[4]);
    assert!((num(main, "mz").unwrap() - 300.1003).abs() < 2e-4);
    assert_eq!(
        (num(main, "intensity"), num(main, "scans"), num(main, "rsd")),
        (Some(1000.0), Some(40.0), Some(0.0))
    );
    assert_eq!(
        (num(main, "charge"), num(main, "isotope")),
        (Some(1.0), Some(0.0))
    );
    assert_eq!(
        (num(iso, "isotope"), num(iso, "mono_mz")),
        (Some(1.0), num(main, "mz"))
    );
    assert_eq!(
        (
            num(rare, "intensity"),
            num(rare, "scans"),
            num(rare, "share")
        ),
        (Some(40.0), Some(20.0), Some(50.0))
    );
    assert!(rare.get("charge").is_some_and(|c| c.f64().is_none()));
    assert!((num(rare, "rsd").unwrap() - 101.3).abs() < 0.05);
    assert_eq!(
        (num(two, "charge"), num(two, "isotope")),
        (Some(2.0), Some(1.0))
    );
}

#[test]
fn a_stretch_and_a_list_of_scans_take_only_their_scans() {
    let mut r = routes(FT, false, |i| {
        vec![(if i < 10 { 200.1 } else { 250.1 }, 100.0)]
    });
    let v = ask(&mut r, "level=1&rt0=0&rt1=0.201");
    assert_eq!(
        (num(&v, "scans"), num(&v, "n_ions")),
        (Some(10.0), Some(1.0))
    );
    let v = ask(&mut r, "level=1&scans=8-11");
    let ions = v.get("ions").unwrap().arr();
    assert_eq!(
        (
            num(&v, "scans"),
            num(&ions[0], "scans"),
            num(&ions[1], "share")
        ),
        (Some(4.0), Some(2.0), Some(50.0))
    );
    // a stretch with no scan is named, and a level the file lacks says no infinite times
    let mut lost = |q: &str| {
        let e = r.spec_ions_route(&Query::parse(q)).unwrap_err();
        e.params[0].1.to_string()
    };
    assert_eq!(
        lost("level=1&rt0=5&rt1=6"),
        "between 5 and 6 min at MS level 1"
    );
    assert_eq!(lost("level=2"), "at MS level 2");
}

#[test]
fn unit_resolution_gives_a_row_per_nominal_mass() {
    let mut r = routes("ITMS + c ESI Full ms [100.00-900.00]", false, |i| {
        vec![
            (300.0 + (i % 3) as f64 * 0.1, 100.0),
            (301.1, 18.0),
            (500.2, 0.05),
        ]
    });
    let v = ask(&mut r, "level=1");
    let ions = v.get("ions").unwrap().arr();
    assert_eq!((ions.len(), num(&v, "n_below")), (2, Some(1.0)), "{ions:?}");
    assert_eq!(
        (num(&ions[0], "scans"), num(&ions[1], "isotope")),
        (Some(40.0), Some(1.0))
    );
}

#[test]
fn a_profile_gives_its_tops() {
    // 12 ppm wide at half height, points 3 ppm apart
    let peak = |c: f64, h: f64| {
        (-12i32..=12).map(move |k| {
            (
                c * (1.0 + f64::from(k) * 3e-6),
                h * (-(f64::from(k) * 3.0 / 5.1).powi(2) / 2.0).exp(),
            )
        })
    };
    let mut r = routes(FT, true, |_| {
        peak(300.1, 1000.0)
            .chain(peak(300.1 * 1.00004, 300.0))
            .fold(Vec::new(), |mut v: Vec<(f64, f64)>, p| {
                v.push(p);
                v.sort_by(|a, b| a.0.total_cmp(&b.0));
                v
            })
    });
    let v = ask(&mut r, "level=1&min_rel=1");
    let ions = v.get("ions").unwrap().arr();
    assert_eq!(ions.len(), 2, "{ions:?}");
    assert!((num(&ions[0], "mz").unwrap() / 300.1 - 1.0).abs() < 2e-6);
    assert!((num(&ions[0], "intensity").unwrap() - 1000.0).abs() < 60.0);
    assert_eq!(num(&ions[1], "scans"), Some(40.0));
}

#[test]
fn small_intensities_are_not_written_as_zero() {
    let of = |k: f64| {
        let mut r = routes("", false, |_| vec![(150.1, 4e3 * k), (300.2, 250.0 * k)]);
        let v = ask(&mut r, "");
        let ions = v.get("ions").unwrap().arr();
        ions.iter()
            .map(|i| num(i, "intensity").unwrap())
            .collect::<Vec<f64>>()
    };
    assert_eq!(of(1.0), [4000.0, 250.0]);
    assert_eq!(of(2e-8), [8e-5, 5e-6]);
}
