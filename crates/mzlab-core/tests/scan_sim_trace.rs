//! A run that writes a full scan and a SIM scan in turn (GC-MS Scan/SIM): every trace of the level holds one type of scan, the same one through the
//! index, the binary route, the sweep and the scans read before the index exists; a channel filter still picks its own scans.
#![allow(clippy::indexing_slicing)]

#[path = "fake_reader/mod.rs"]
mod finto;

use std::io::Cursor;

use finto::{Card, Finto};
use mzlab_core::idxread::Index;
use mzlab_core::json::{self, Value};
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::SpectrumExtra;
use mzlab_core::readers::Reader;
use mzlab_core::readerxic::{piece, Ask, Trace};
use mzlab_core::routes::{Query, Routes};
use mzlab_core::{mzidx, upload};

/// How the scans of a run say that they are SIM scans: in the filter text, or only with the mark a reader gives (`MS:1000582` in an mzML).
const SAID: [bool; 2] = [true, false];

/// 200 scans: the even ones cover 40-300 with ions 91 and 120, the odd ones measure 120 and 350 only, ten times as strong. One peak at scan 100.
fn run(named: bool) -> Finto {
    let cards = (0..200).map(|k| {
        let sim = k % 2 == 1;
        let peak = 1000.0 * (-0.5 * ((k as f64 - 100.0) / 12.0).powi(2)).exp() + 5.0;
        let ions: &[(f64, f64)] = if sim {
            &[(120.0, 10.0), (350.0, 4.0)]
        } else {
            &[(91.0, 1.0), (120.0, 1.0)]
        };
        let spettro = Spectrum {
            index: k,
            id: format!("scan={}", k + 1),
            level: 1,
            rt: 3.0 + k as f64 * 0.005,
            polarity: 1,
            profile: false,
            filter: match (named, sim) {
                (false, _) => "",
                (_, true) => "EI SIM",
                _ => "EI scan",
            }
            .into(),
            precursor: None,
            mz: ions.iter().map(|i| i.0).collect(),
            intensity: ions.iter().map(|i| (i.1 * peak) as f32).collect(),
            wide: None,
        };
        Card {
            spettro,
            extra: SpectrumExtra {
                sim: sim && !named,
                ..Default::default()
            },
        }
    });
    Finto::from_sheets(cards.collect())
}

fn routes(l: &mut Finto) -> Routes<Vec<u8>> {
    let p = upload::prepare_reader(l, 0, &[], "x.raw").unwrap();
    let mut out = Cursor::new(Vec::new());
    mzidx::build_reader(&p.table, l, 0, &mut out, mzidx::DEFAULT_BUDGET).unwrap();
    let b = out.into_inner();
    let size = b.len() as u64;
    Routes::new(Index::open(b, size).unwrap())
}

fn ask(r: &mut Routes<Vec<u8>>, path: &str, q: &str) -> (Vec<f64>, Vec<f64>) {
    let text = r.handle(path, &Query::parse(q)).unwrap().unwrap();
    let v = json::parse(text.as_bytes()).unwrap();
    let list = |k| {
        (v.get(k).unwrap() as &Value)
            .arr()
            .iter()
            .map(|x| x.f64().unwrap())
            .collect()
    };
    (list("rt"), list("y"))
}

#[test]
fn an_ion_of_one_type_has_no_zero_between_its_points() {
    for named in SAID {
        let mut r = routes(&mut run(named));
        // measured by the full scans alone, by both (the full scans answer), by the SIM scans alone
        for (mz, first, kind) in [
            (91.0, 3.0, "full"),
            (120.0, 3.0, "full"),
            (350.0, 3.005, "sim"),
        ] {
            let (rt, y) = r.xic_raw(mz, 0.3, 1).unwrap();
            assert_eq!(rt.len(), 100, "{mz}");
            assert!((rt[0] - first).abs() < 1e-9, "{mz}: {}", rt[0]);
            assert!(y.iter().all(|v| *v > 0.0), "{mz}");
            assert_eq!(r.xic_type(mz, 0.3, 1).unwrap(), Some(kind));
        }
        // no signal at all: the full scans, all zero
        let (rt, y) = r.xic_raw(200.0, 0.3, 1).unwrap();
        assert!(rt.len() == 100 && y.iter().all(|v| *v == 0.0));
    }
}

#[test]
fn every_way_to_the_trace_gives_the_same_points() {
    for named in SAID {
        let mut l = run(named);
        let mut r = routes(&mut l);
        let mz = [91.0, 120.0, 200.0, 350.0];
        let a = Ask {
            windows: mz.iter().map(|m| (*m, 0.3)).collect(),
            level: 1,
            pol: None,
        };
        let n = l.index(0).unwrap().len();
        let mut t = Trace::new(&a);
        for k in (0..n).step_by(37) {
            assert!(t.push(piece(&mut l, 0, &a, k, k + 37).unwrap()));
        }
        for smooth in [None, Some(3)] {
            let sweep = r.sweep_traces(&mz, &[0.3; 4], 1, smooth).unwrap();
            for (w, &m) in mz.iter().enumerate() {
                let q = format!(
                    "mz={m}&tol=0.3{}",
                    if smooth.is_some() { "&smooth=3" } else { "" }
                );
                let one = match smooth {
                    None => r.xic(m, 0.3, 1).unwrap(),
                    Some(_) => r.handle("/api/xic", &Query::parse(&q)).unwrap().unwrap(),
                };
                assert_eq!(sweep[w], one, "{m} {smooth:?}");
            }
        }
        for (w, &m) in mz.iter().enumerate() {
            assert_eq!(t.one(w), r.xic_raw(m, 0.3, 1).unwrap(), "{m}");
            let mut bin = vec![0.0; 2 * r.xic_len(1)];
            let n = r.xic_into(m, 0.3, 1, &mut bin).unwrap();
            assert_eq!(t.rounded(w), bin[..2 * n], "{m}");
        }
    }
}

#[test]
fn the_total_and_the_base_peak_do_not_jump_between_the_types() {
    for named in SAID {
        let mut r = routes(&mut run(named));
        for kind in ["tic", "bpc"] {
            let (rt, y) = ask(&mut r, "/api/chrom", &format!("kind={kind}"));
            assert_eq!(rt.len(), 100, "{kind}");
            assert!(
                y.windows(2).all(|w| w[1] / w[0] < 2.0 && w[0] / w[1] < 2.0),
                "{kind}"
            );
        }
    }
}

#[test]
fn a_channel_takes_its_own_scans() {
    for named in SAID {
        let mut r = routes(&mut run(named));
        let ids = if named {
            ["ms:EI scan", "ms:EI SIM"]
        } else {
            ["ms:ms1", "ms:SIM"]
        };
        for (id, first, factor) in [(ids[0], 3.0, 1.0), (ids[1], 3.005, 10.0)] {
            let (rt, y) = ask(&mut r, "/api/xic", &format!("mz=120&tol=0.3&channel={id}"));
            assert_eq!((rt.len(), rt[0]), (100, first), "{id}");
            assert!((y[0] / factor - 5.0).abs() < 0.1, "{id}: {}", y[0]);
            let (rt, _) = ask(&mut r, "/api/chrom", &format!("kind=tic&channel={id}"));
            assert_eq!((rt.len(), rt[0]), (100, first), "{id}");
        }
    }
}
