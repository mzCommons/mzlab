//! The scans of a Waters lock mass are no point of a trace and no part of a mean spectrum, at any level: a run with them answers as the same run without them,
//! through the index, the sweep, the binary route and the scans read before the index exists. Their channel still shows them. Invented values.
#![allow(clippy::indexing_slicing)]

#[path = "fake_reader/mod.rs"]
mod finto;

use std::io::Cursor;

use finto::{Card, Finto};
use mzlab_core::idxread::Index;
use mzlab_core::mzml::Spectrum;
use mzlab_core::readers::Reader;
use mzlab_core::readerxic::{piece, Ask, Trace};
use mzlab_core::routes::{Query, Routes};
use mzlab_core::{mzidx, upload};

const ION: f64 = 310.25;
const REFERENCE: f64 = 455.5;

#[derive(Clone, Copy, PartialEq)]
enum Lock {
    No,
    Yes,
    Alone,
}

/// 120 scans of `level`; with `lock`, a reference scan after each tenth one, the first before all; `Alone` keeps only those.
fn run(level: u8, lock: Lock) -> Finto {
    let mut cards = Vec::new();
    let mut add = |filter: &str, n: usize, rt: f64, ions: [(f64, f64); 2]| {
        let spettro = Spectrum {
            index: 0,
            id: format!("scan={n}"),
            level,
            rt,
            polarity: 1,
            filter: filter.into(),
            mz: ions.iter().map(|i| i.0).collect(),
            intensity: ions.iter().map(|i| i.1 as f32).collect(),
            ..Default::default()
        };
        cards.push(Card {
            spettro,
            extra: Default::default(),
        });
    };
    for k in 0..120 {
        let t = 1.0 + k as f64 * 0.01;
        if k % 10 == 0 && lock != Lock::No {
            let y = 9e5 + k as f64;
            let ions = [(REFERENCE, y), (REFERENCE + 1.0, y / 5.0)];
            add("function 3 lock mass", 1000 + k, t - 0.004, ions);
        }
        if lock != Lock::Alone {
            let y = 40.0 + 1e4 * (-0.5 * ((k as f64 - 60.0) / 6.0).powi(2)).exp();
            add("function 1 MSe", k + 1, t, [(ION, y), (ION + 1.0, y / 4.0)]);
        }
    }
    Finto::from_sheets(cards)
}

fn routes(l: &mut Finto) -> Routes<Vec<u8>> {
    let p = upload::prepare_reader(l, 0, &[], "x.raw").unwrap();
    let mut out = Cursor::new(Vec::new());
    mzidx::build_reader(&p.table, l, 0, &mut out, mzidx::DEFAULT_BUDGET).unwrap();
    let b = out.into_inner();
    let size = b.len() as u64;
    Routes::new(Index::open(b, size).unwrap())
}

fn get(r: &mut Routes<Vec<u8>>, path: &str, q: &str) -> String {
    r.handle(path, &Query::parse(q)).unwrap().unwrap()
}

#[test]
fn a_run_with_a_lock_mass_answers_as_the_run_without_it() {
    for level in [1, 2] {
        let mut with = routes(&mut run(level, Lock::Yes));
        let mut without = routes(&mut run(level, Lock::No));
        assert_eq!(with.idx.scans.iter().filter(|s| s.is_lock()).count(), 12);
        assert_eq!(with.xic_len(level), 120);
        let mz = [ION, REFERENCE, 200.0];
        for smooth in [None, Some(3)] {
            assert_eq!(
                with.sweep_traces(&mz, &[0.3; 3], level, smooth).unwrap(),
                without.sweep_traces(&mz, &[0.3; 3], level, smooth).unwrap()
            );
        }
        for m in mz {
            let one = without.xic_raw(m, 0.3, level).unwrap();
            assert_eq!(one.0.len(), 120);
            assert_eq!(with.xic_raw(m, 0.3, level).unwrap(), one, "{m}");
            assert_eq!(with.xic_type(m, 0.3, level).unwrap(), None);
            let mut bins = [vec![0.0; 240], vec![0.0; 240]];
            assert_eq!(with.xic_into(m, 0.3, level, &mut bins[0]).unwrap(), 120);
            assert_eq!(without.xic_into(m, 0.3, level, &mut bins[1]).unwrap(), 120);
            assert_eq!(bins[0], bins[1]);
        }
        for (path, q) in [
            ("/api/chrom", "kind=tic"),
            ("/api/chrom", "kind=bpc"),
            ("/api/chrom", "kind=tic&mz0=300&mz1=500"),
        ] {
            let q = format!("{q}&level={level}");
            assert_eq!(
                get(&mut with, path, &q),
                get(&mut without, path, &q),
                "{path} {q}"
            );
        }
        // a mean spectrum: the scans keep the places they have in the file (`i0`, `i1`)
        let q = format!("rt0=1.495&rt1=1.705&level={level}");
        let [a, b] = [&mut with, &mut without].map(|r| get(r, "/api/spectrum", &q));
        let lines = |t: &str| t.split(",\"scans\"").next().map(str::to_string);
        assert!(a.contains("\"scans\":21"), "{a}");
        assert_eq!(lines(&a), lines(&b));
        // the scan nearest to a point of the trace is one of its scans
        let near = get(
            &mut with,
            "/api/nearest_scan",
            &format!("rt=1.496&level={level}"),
        );
        assert!(near.contains("function 1 MSe"), "{near}");
    }
}

#[test]
fn the_scans_read_before_the_index_give_the_same_trace() {
    for lock in [Lock::No, Lock::Yes, Lock::Alone] {
        for level in [1, 2] {
            let mut l = run(level, lock);
            let mut r = routes(&mut l);
            let mz = [ION, REFERENCE];
            let a = Ask {
                windows: mz.iter().map(|m| (*m, 0.3)).collect(),
                level,
                pol: None,
            };
            let n = l.index(0).unwrap().len();
            let mut t = Trace::new(&a);
            for k in (0..n).step_by(17) {
                assert!(t.push(piece(&mut l, 0, &a, k, k + 17).unwrap()));
            }
            assert_eq!((t.len(), t.at().len()), (r.xic_len(level), t.len()));
            for (w, &m) in mz.iter().enumerate() {
                assert_eq!(t.one(w), r.xic_raw(m, 0.3, level).unwrap(), "{m}");
            }
        }
    }
}

#[test]
fn the_lock_mass_is_shown_by_its_channel_and_when_nothing_else_is_there() {
    let mut r = routes(&mut run(1, Lock::Yes));
    let points = |t: &str| t.split("\"y\"").next().unwrap().matches(',').count();
    let all = get(
        &mut r,
        "/api/chrom",
        "kind=tic&channel=ms:function 3 lock mass",
    );
    assert_eq!(points(&all), 12, "{all}");
    let own = get(&mut r, "/api/chrom", "kind=tic&channel=ms:function 1 MSe");
    assert_eq!(own, get(&mut r, "/api/chrom", "kind=tic"));

    let mut r = routes(&mut run(1, Lock::Alone));
    let (rt, y) = r.xic_raw(REFERENCE, 0.3, 1).unwrap();
    assert!(rt.len() == 12 && y.iter().all(|v| *v > 8e5));
}
