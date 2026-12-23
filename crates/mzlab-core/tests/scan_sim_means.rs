//! A run that takes a full scan and a SIM scan in turn: areas, isotope and companion checks and mean spectra are those of the same run without the scans
//! of the other type. Invented values.
#![allow(clippy::indexing_slicing)]

#[path = "fake_reader/mod.rs"]
mod finto;

use std::io::Cursor;

use finto::{Card, Finto};
use mzlab_core::idxread::Index;
use mzlab_core::json::{self, Value};
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::SpectrumExtra;
use mzlab_core::routes::{Query, Routes};
use mzlab_core::{mzidx, upload};

/// Full scans with 91, 120 and 121; SIM scans with 120 and 350, ten times as strong. One peak at 3.5 min. `full`, `sim`: the types written.
fn run(full: bool, sim: bool) -> Routes<Vec<u8>> {
    let cards = (0..200)
        .filter(|k| if k % 2 == 1 { sim } else { full })
        .enumerate()
        .map(|(at, k)| {
            let ions: &[(f64, f64)] = if k % 2 == 1 {
                &[(120.0, 10.0), (350.0, 4.0)]
            } else {
                &[(91.0, 3.0), (120.0, 1.0), (121.0, 0.1)]
            };
            let x = (k as f64 - 100.0) / 12.0;
            let peak = 4000.0 * (-0.5 * x * x).exp() + 10.0;
            let spettro = Spectrum {
                index: at,
                id: format!("scan={}", at + 1),
                level: 1,
                rt: 3.0 + k as f64 * 0.005,
                polarity: 1,
                profile: false,
                filter: if k % 2 == 1 { "EI SIM" } else { "EI scan" }.into(),
                precursor: None,
                // a calibration that drifts: the mass tells which scans it was read in
                mz: ions
                    .iter()
                    .map(|i| i.0 + (k as f64 - 100.0) * 1e-5)
                    .collect(),
                intensity: ions.iter().map(|i| (i.1 * peak).round() as f32).collect(),
                wide: None,
            };
            Card {
                spettro,
                extra: SpectrumExtra::default(),
            }
        });
    let mut l = Finto::from_sheets(cards.collect());
    let p = upload::prepare_reader(&mut l, 0, &[], "x.raw").unwrap();
    let mut out = Cursor::new(Vec::new());
    mzidx::build_reader(&p.table, &mut l, 0, &mut out, mzidx::DEFAULT_BUDGET).unwrap();
    let b = out.into_inner();
    let size = b.len() as u64;
    Routes::new(Index::open(b, size).unwrap())
}

fn ask(r: &mut Routes<Vec<u8>>, path: &str, q: &str) -> Value {
    let q = Query::parse(q);
    let text = match path {
        "xic" => r.raw_xic_route(&q),
        "iso" => r.raw_isotopes_route(&q),
        "comp" => r.raw_companions_route(&q),
        "scan" => r.raw_scan_route(&q),
        "sum" => r.spec_sum_route(&q),
        "peak" => r.spec_peak_route(&q),
        _ => r.handle(path, &q),
    };
    json::parse(text.unwrap().unwrap().as_bytes()).unwrap()
}

#[test]
fn every_answer_is_that_of_the_run_without_the_sim_scans() {
    let (mut mixed, mut full) = (run(true, true), run(true, false));
    for (path, q) in [
        ("iso", "mz=120&rt=3.2,3.8"),
        ("comp", "mz=91&rt=3.2,3.8"),
        ("scan", "rt=3.4,3.6"),
        ("sum", "rt0=3.4&rt1=3.6"),
        ("peak", "rt0=3.3&rt1=3.7"),
    ] {
        assert_eq!(ask(&mut mixed, path, q), ask(&mut full, path, q), "{path}");
    }
    // the places of the scans in the level (`i0`, `i1`, `n`) stay those of the file: the spectrum itself is the same
    let q = "rt0=3.4&rt1=3.6";
    let (a, b) = (
        ask(&mut mixed, "/api/spectrum", q),
        ask(&mut full, "/api/spectrum", q),
    );
    for k in ["mz", "y", "scans"] {
        assert_eq!(a.get(k), b.get(k), "{k}");
    }
}

#[test]
fn each_mass_of_raw_xic_is_read_in_the_scans_that_measure_it() {
    let (mut mixed, mut full, mut sim) = (run(true, true), run(true, false), run(false, true));
    let rows = |r: &mut Routes<Vec<u8>>, mz: &str| {
        let a = ask(r, "xic", &format!("mz={mz}&rt=3.2,3.8&da=0.3"));
        (
            a.get("scan_time_s").cloned(),
            a.get("rows").unwrap().arr().to_vec(),
        )
    };
    // 350 is a mass of the SIM scans alone, between two of the full scans
    let (dt, got) = rows(&mut mixed, "91,350,120");
    let (dt_full, of_full) = rows(&mut full, "91,120");
    let of_sim = rows(&mut sim, "350").1;
    assert_eq!(dt, dt_full);
    for (row, want, kind) in [
        (&got[0], &of_full[0], "full"),
        (&got[1], &of_sim[0], "sim"),
        (&got[2], &of_full[1], "full"),
    ] {
        assert_eq!(row.get("scan_type").unwrap().str(), Some(kind));
        assert_eq!(row.get("verdict").unwrap().str(), Some("peak"));
        for k in [
            "mz", "area", "height", "sn", "points", "start_rt", "end_rt", "rule",
        ] {
            assert_eq!(row.get(k), want.get(k), "{k}");
        }
        assert!(want.get("scan_type").is_none());
    }
    // no mass of the full scans: the SIM scans answer for all of it
    assert_eq!(rows(&mut mixed, "350").0, rows(&mut sim, "350").0);
}

#[test]
fn a_channel_or_a_window_of_sim_scans_alone_still_gives_them() {
    let (mut mixed, mut sim) = (run(true, true), run(false, true));
    // scan 101 alone
    let q = "rt0=3.504&rt1=3.506";
    for path in ["/api/spectrum", "sum"] {
        let (a, b) = (ask(&mut mixed, path, q), ask(&mut sim, path, q));
        for k in ["mz", "y", "scans", "n_scans"] {
            assert_eq!(a.get(k), b.get(k), "{path} {k}");
        }
    }
    let list = ask(&mut mixed, "/api/channels", "");
    let id = (list.get("channels").unwrap().arr().iter())
        .map(|c| c.get("id").unwrap().str().unwrap().to_string())
        .find(|id| id.to_lowercase().contains("sim"))
        .unwrap();
    let a = ask(
        &mut mixed,
        "/api/spectrum",
        &format!("rt0=3.4&rt1=3.6&filt=channel:{id}"),
    );
    let b = ask(&mut sim, "/api/spectrum", "rt0=3.4&rt1=3.6");
    assert_eq!((a.get("mz"), a.get("y")), (b.get("mz"), b.get("y")));
    // after all of it the traces of the run are as before: the choice lasts one question
    let trace = |r: &mut Routes<Vec<u8>>| r.xic(120.0, 0.3, 1).unwrap();
    assert_eq!(trace(&mut mixed), trace(&mut run(true, true)));
}

#[test]
fn the_control_charts_read_the_mass_in_the_scans_of_the_peak() {
    let q = "k=0&roles=qc&mz=120&rt=3.5&win=0.5&tol=20&unit=ppm";
    let row = |mut r: Routes<Vec<u8>>| {
        let plan = mzlab_core::qaqc::plan(&Query::parse(q)).unwrap().unwrap();
        let row = plan.measure(0, &mut r).unwrap().unwrap();
        plan.finish(&[row])
    };
    assert_eq!(row(run(true, true)), row(run(true, false)));
}
