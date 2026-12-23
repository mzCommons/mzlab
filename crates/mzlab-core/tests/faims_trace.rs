//! A run that takes a survey at each of three FAIMS voltages in turn, or two SIM scans with their own masses: a trace has one point for each cycle, the sum of its scans, whichever way it is read.
//! Invented values.
#![allow(clippy::indexing_slicing)]

#[path = "fake_reader/mod.rs"]
mod finto;

use std::io::Cursor;

use finto::{Card, Finto};
use mzlab_core::idxread::Index;
use mzlab_core::json::{self, Value};
use mzlab_core::mzml::Spectrum;
use mzlab_core::readers::Reader;
use mzlab_core::readerxic::{piece, Ask, Trace};
use mzlab_core::routes::{Query, Routes};
use mzlab_core::{mzidx, upload};

const VOLTS: [&str; 3] = ["-40.00", "-60.00", "-80.00"];
const CYCLES: usize = 80;
/// m/z and share of the signal at each voltage.
const IONS: [(f64, [f64; 3]); 3] = [
    (200.1, [0.0, 0.0, 1.0]),
    (300.2, [0.25, 0.75, 0.0]),
    (400.3, [1.0, 1.0, 1.0]),
];

fn height(cycle: usize) -> f64 {
    (8000.0 * (-0.5 * ((cycle as f64 - 40.0) / 5.0).powi(2)).exp()).round() + 4.0
}

/// Each cycle: a survey per voltage, then the product ions of 300.2 at the first two, where only the first gives the fragment 150.1.
fn run(volts: usize) -> Finto {
    let mut cards = Vec::new();
    for c in 0..CYCLES {
        for (v, cv) in VOLTS.iter().enumerate().take(volts) {
            let ions: Vec<(f64, f64)> = (IONS.iter())
                .filter(|i| i.1[v] > 0.0)
                .map(|i| (i.0, i.1[v] * height(c)))
                .collect();
            let full = format!("FTMS + p NSI cv={cv} Full ms [150.0000-900.0000]");
            cards.push((1, full, None, ions));
        }
        for (v, cv) in VOLTS.iter().enumerate().take(volts.min(2)) {
            let ions = vec![(150.1, if v == 0 { height(c) } else { 0.0 }), (170.2, 40.0)];
            let ms2 = format!("FTMS + c NSI cv={cv} Full ms2 300.2000@hcd30.00 [50.0000-320.0000]");
            cards.push((2, ms2, Some(300.2), ions));
        }
    }
    let sheet = |(k, (level, filter, precursor, ions)): (usize, (u8, String, _, Vec<_>))| Card {
        spettro: Spectrum {
            index: k,
            id: format!("controllerType=0 controllerNumber=1 scan={}", k + 1),
            level,
            rt: k as f64 * 0.01,
            polarity: 1,
            filter: filter.into(),
            precursor,
            mz: ions.iter().map(|i: &(f64, f64)| i.0).collect(),
            intensity: ions.iter().map(|i| i.1 as f32).collect(),
            ..Default::default()
        },
        extra: Default::default(),
    };
    Finto::from_sheets(cards.into_iter().enumerate().map(sheet).collect())
}

fn routes(l: &mut Finto) -> Routes<Vec<u8>> {
    let p = upload::prepare_reader(l, 0, &[], "x.raw").unwrap();
    let mut out = Cursor::new(Vec::new());
    mzidx::build_reader(&p.table, l, 0, &mut out, mzidx::DEFAULT_BUDGET).unwrap();
    let b = out.into_inner();
    let size = b.len() as u64;
    Routes::new(Index::open(b, size).unwrap())
}

fn ask(r: &mut Routes<Vec<u8>>, path: &str, q: &str) -> Value {
    let text = r.handle(path, &Query::parse(q)).unwrap().unwrap();
    json::parse(text.as_bytes()).unwrap()
}

fn list(v: &Value, k: &str) -> Vec<f64> {
    (v.get(k).unwrap().arr().iter())
        .map(|x| x.f64().unwrap())
        .collect()
}

#[test]
fn an_ion_of_one_voltage_gives_one_point_for_each_cycle() {
    let mut r = routes(&mut run(3));
    assert_eq!(r.xic_len(1), CYCLES);
    for (mz, of) in IONS {
        let (rt, y) = r.xic_raw(mz, 0.01, 1).unwrap();
        assert_eq!((rt.len(), y.len()), (CYCLES, CYCLES), "{mz}");
        let whole: f64 = of.iter().sum();
        for (c, v) in y.iter().enumerate() {
            assert!((v - whole * height(c)).abs() < 0.01, "{mz} {c}: {v}");
        }
        // the mean time of the three surveys
        assert!((rt[1] - 0.06).abs() < 1e-9, "{}", rt[1]);
    }
    assert_eq!(
        r.idx.trace_adds(1, None),
        ",\"voltages\":[\"-40.00\",\"-60.00\",\"-80.00\"]"
    );
}

/// Two SIM scans in turn, each with its own windows: 200.1 is in the first, 300.2 and 400.3 in the second.
fn two_ranges() -> Finto {
    let sheet = |k: usize| {
        let (filter, ions): (_, &[f64]) = match k % 2 {
            0 => (
                "FTMS + p NSI SIM ms [198.0000-202.0000, 500.0000-504.0000]",
                &[200.1],
            ),
            _ => ("FTMS + p NSI SIM ms [298.0000-402.0000]", &[300.2, 400.3]),
        };
        Card {
            spettro: Spectrum {
                index: k,
                id: format!("controllerType=0 controllerNumber=1 scan={}", k + 1),
                level: 1,
                rt: k as f64 * 0.01,
                polarity: 1,
                filter: filter.into(),
                mz: ions.to_vec(),
                intensity: vec![height(k / 2) as f32; ions.len()],
                ..Default::default()
            },
            extra: Default::default(),
        }
    };
    Finto::from_sheets((0..2 * CYCLES).map(sheet).collect())
}

#[test]
fn an_ion_of_one_mass_range_has_no_zero_between_its_points() {
    let mut r = routes(&mut two_ranges());
    for (mz, _) in IONS {
        let (rt, y) = r.xic_raw(mz, 0.01, 1).unwrap();
        assert_eq!((rt.len(), rt[1]), (CYCLES, 0.025), "{mz}");
        assert!(y.iter().enumerate().all(|(c, v)| *v == height(c)), "{mz}");
    }
}

#[test]
fn every_way_to_the_trace_gives_the_same_points() {
    for run in [run(3), two_ranges()] {
        same_points(run);
    }
}

fn same_points(mut l: Finto) {
    let mut r = routes(&mut l);
    let mz = IONS.map(|i| i.0);
    let a = Ask {
        windows: mz.iter().map(|m| (*m, 0.01)).collect(),
        level: 1,
        pol: None,
    };
    let n = l.index(0).unwrap().len();
    let mut t = Trace::new(&a);
    // pieces that end in the middle of a cycle
    for k in (0..n).step_by(17) {
        assert!(t.push(piece(&mut l, 0, &a, k, k + 17).unwrap()));
    }
    let sweep = r.sweep_traces(&mz, &[0.01; 3], 1, None).unwrap();
    for (w, &m) in mz.iter().enumerate() {
        assert_eq!(t.one(w), r.xic_raw(m, 0.01, 1).unwrap(), "{m}");
        assert_eq!(sweep[w], r.xic(m, 0.01, 1).unwrap(), "{m}");
        let mut bin = vec![0.0; 2 * r.xic_len(1)];
        assert_eq!(r.xic_into(m, 0.01, 1, &mut bin).unwrap(), CYCLES);
        assert_eq!(t.rounded(w), bin, "{m}");
    }
}

#[test]
fn the_total_is_no_saw_and_a_channel_keeps_its_own_scans() {
    let mut r = routes(&mut run(3));
    for kind in ["tic", "bpc"] {
        let y = list(&ask(&mut r, "/api/chrom", &format!("kind={kind}")), "y");
        assert_eq!(y.len(), CYCLES, "{kind}");
        assert!(y[..40].windows(2).all(|w| w[0] <= w[1]), "{kind}");
    }
    let id = "ms:FTMS + p NSI cv=-80.00 Full ms";
    let q = format!(
        "mz=200.1&tol=0.01&channel={}",
        id.replace('+', "%2B").replace(' ', "%20")
    );
    let one = ask(&mut r, "/api/xic", &q);
    assert_eq!(list(&one, "rt")[0], 0.02);
    assert_eq!(list(&one, "y").len(), CYCLES);
}

#[test]
fn a_file_with_one_voltage_keeps_a_point_for_every_scan() {
    let mut r = routes(&mut run(1));
    let (rt, _) = r.xic_raw(300.2, 0.01, 1).unwrap();
    assert_eq!((rt.len(), rt[0]), (CYCLES, 0.0));
    assert_eq!(r.idx.trace_adds(1, None), "");
}

#[test]
fn the_scan_of_a_click_is_the_one_where_the_ion_passes() {
    let mut r = routes(&mut run(3));
    // cycle 2 starts at scan 10: its middle survey is the nearest to the point of the trace
    let sid = |r: &mut _, q: &str| {
        let v = ask(r, "/api/nearest_scan", &format!("level=1&rt=0.11{q}"));
        v.get("sid").unwrap().f64().unwrap()
    };
    assert_eq!(sid(&mut r, ""), 11.0);
    assert_eq!(sid(&mut r, "&mz=200.1&tol=0.01"), 12.0);
    assert_eq!(sid(&mut r, "&mz=300.2&tol=0.01"), 11.0);
    // an ion no scan of the cycle has: the nearest scan
    assert_eq!(sid(&mut r, "&mz=555.5&tol=0.01"), 11.0);
}

#[test]
fn a_fragment_of_a_precursor_measured_at_two_voltages_has_its_whole_area() {
    let mut r = routes(&mut run(3));
    let q = "op=xic&precursor=300.2&product=150.1&rt=1.2,2.8&points=1";
    let t = mzlab_core::rawinfo::handle(&mut r, "/api/rawms2", &Query::parse(q))
        .unwrap()
        .unwrap();
    let v = json::parse(t.as_bytes()).unwrap();
    let y: Vec<f64> = (v.get("points").unwrap().get("y").unwrap().arr()[0]
        .arr()
        .iter())
    .map(|x| x.f64().unwrap())
    .collect();
    assert!(y.iter().all(|v| *v > 0.0), "{y:?}");
    assert_eq!(v.get("voltages").unwrap().arr().len(), 2);
    let row = &v.get("rows").unwrap().arr()[0];
    assert_eq!(row.get("verdict").unwrap().str(), Some("peak"));
}
