//! An XIC read straight from the scans of a reader (`readerxic`) equals bit for bit the XIC of the index built from that reader (`Routes::xic_raw`,
//! `Routes::xic_into`): every level and polarity part, windows on equal m/z, out-of-range m/z, empty scans, a file whose survey is high-resolution
//! and one that is not; and a trace of the first pieces is a prefix of the whole one.
#![allow(clippy::indexing_slicing)]
#![allow(clippy::disallowed_methods)]

#[path = "fake_reader/routes.rs"]
mod routes;

mod fake_reader;

use routes::routes;

use fake_reader::Finto;
use mzlab_core::readers::Reader;
use mzlab_core::readerxic::{piece, Ask, Trace};

fn bits(v: &[f64]) -> Vec<u64> {
    v.iter().map(|x| x.to_bits()).collect()
}

/// The whole trace in pieces of `step` scans.
fn whole(l: &mut Finto, ask: &Ask, step: usize) -> Trace {
    let n = l.index(0).unwrap().len();
    let mut t = Trace::new(ask);
    let mut k = 0;
    while k < n {
        assert!(t.push(piece(l, 0, ask, k, k + step).unwrap()));
        k += step;
    }
    t
}

fn windows() -> Vec<(f64, f64)> {
    let mut w = Vec::new();
    for k in 0..40 {
        for tol in [0.0, 0.004, 0.35, 5.0] {
            w.push((50.0 + f64::from(k) * 37.31, tol));
        }
    }
    // the coarse grid of the made-up reader (equal m/z in many scans), its out-of-range values and a window with nothing
    w.extend([
        (100.0, 0.0),
        (110.5, 0.25),
        (-5.0, 0.5),
        (12345.6, 0.01),
        (99.999_999_9, 1e-7),
        (1.0e6, 0.1),
    ]);
    w
}

fn compare(l: &mut Finto, hr: bool) {
    let mut r = routes(l);
    assert_eq!(r.idx.hr1(), hr);
    let mut compared = 0;
    for level in [1u8, 2, 3, 9] {
        for pol in [None, Some(1), Some(-1)] {
            r.pol = pol;
            let ask = Ask {
                windows: windows(),
                level,
                pol,
            };
            let t = whole(l, &ask, 37);
            assert_eq!(t.hr(), hr && level == 1);
            let n = r.xic_len(level);
            for (w, &(mz, tol)) in ask.windows.iter().enumerate() {
                let (rt, y) = r.xic_raw(mz, tol, level).unwrap();
                // some scans of the made-up reader are SIM scans: the trace holds one type (`scanturn`)
                let got = t.one(w);
                assert_eq!(bits(&got.0), bits(&rt), "rt, level {level} {pol:?}");
                assert_eq!(
                    bits(&got.1),
                    bits(&y),
                    "y at {mz} +- {tol}, level {level} {pol:?}"
                );
                let mut bin = vec![0.0; 2 * n];
                let kept = r.xic_into(mz, tol, level, &mut bin).unwrap();
                assert_eq!(kept, rt.len());
                assert_eq!(bits(&t.rounded(w)), bits(&bin[..2 * kept]));
                compared += n;
            }
        }
    }
    assert!(compared > 100_000, "{compared}");
}

#[test]
fn the_trace_of_the_reader_is_the_trace_of_its_index() {
    compare(&mut Finto::vario(600, 120, 90210), true);
}

#[test]
fn a_file_that_is_not_high_resolution_sums_its_survey_as_f64() {
    let mut l = Finto::vario(400, 80, 777);
    for c in &mut l.cards {
        c.spettro.filter = c.spettro.filter.replace("FTMS", "ITMS");
        c.extra.params.retain(|p| p.0 != "opentfraw.resolution");
    }
    compare(&mut l, false);
}

#[test]
fn a_partial_trace_is_a_prefix_and_a_piece_out_of_order_is_refused() {
    let mut l = Finto::vario(500, 60, 4711);
    let ask = Ask {
        windows: vec![(110.5, 0.3), (700.0, 5.0)],
        level: 1,
        pol: None,
    };
    let all = whole(&mut l, &ask, 1000);
    let mut t = Trace::new(&ask);
    for (k0, k1) in [(0, 90), (90, 91), (91, 333)] {
        assert!(t.push(piece(&mut l, 0, &ask, k0, k1).unwrap()));
        for w in 0..2 {
            let (part, full) = (t.raw(w), all.raw(w));
            assert!(!part.0.is_empty() && part.0.len() < full.0.len());
            assert_eq!(bits(&part.0), bits(&full.0[..part.0.len()]));
            assert_eq!(bits(&part.1), bits(&full.1[..part.1.len()]));
        }
    }
    assert_eq!(t.upto, 333);
    assert!(!t.push(piece(&mut l, 0, &ask, 400, 500).unwrap()));
    assert_eq!(t.upto, 333);
    // unsorted m/z in a scan: the sum follows the stored order, as the index does
    let mut l = Finto::vario(200, 50, 99);
    for c in &mut l.cards {
        c.spettro.mz.reverse();
    }
    compare_small(&mut l);
}

fn compare_small(l: &mut Finto) {
    let mut r = routes(l);
    let ask = Ask {
        windows: windows(),
        level: 1,
        pol: None,
    };
    let t = whole(l, &ask, 64);
    for (w, &(mz, tol)) in ask.windows.iter().enumerate() {
        let (rt, y) = r.xic_raw(mz, tol, 1).unwrap();
        assert_eq!(bits(&t.one(w).0), bits(&rt));
        assert_eq!(bits(&t.one(w).1), bits(&y), "{mz} {tol}");
    }
}

#[test]
fn many_readers_give_the_trace_of_one() {
    use mzlab_core::readerxic_par::Job;
    let ask = Ask {
        windows: vec![(110.5, 0.3), (700.0, 5.0)],
        level: 1,
        pol: None,
    };
    let one = whole(&mut Finto::vario(900, 60, 4711), &ask, 1000);
    for threads in [1, 3, 8] {
        let job = Job::new(ask.clone());
        let open =
            || -> mzlab_core::Result<Box<dyn Reader>> { Ok(Box::new(Finto::vario(900, 60, 4711))) };
        job.run(&open, 0, threads, None);
        let s = job.state.lock().unwrap();
        assert!(s.done && s.error.is_none());
        assert_eq!(s.total, Some(900));
        assert_eq!(s.trace, one, "{threads} threads");
    }
    // a reader that does not open is the error of the job, not a short trace
    let job = Job::new(ask);
    let open =
        || -> mzlab_core::Result<Box<dyn Reader>> { Err(mzlab_core::Error::new("err.file.raw")) };
    job.run(&open, 0, 2, None);
    let s = job.state.lock().unwrap();
    assert!(!s.done);
    assert_eq!(s.error.as_ref().map(|e| e.key), Some("err.file.raw"));
}

/// `raw xic` with no index (`rawxic::reader::direct`) gives the members and rows of the index route, byte for byte; a question that needs the
/// index is handed back, and so is a run where full and SIM scans, or positive and negative ones, take turns (each mass is read in one type or in one
/// polarity, `scanturn` and `polturn`).
#[test]
fn raw_xic_without_an_index_is_the_route_of_the_index() {
    use mzlab_core::rawxic::{reader::direct, Ask as Question};
    use mzlab_core::routes::Query;
    // the positive scans before the negative ones, so that a question with no polarity reads the whole level
    let vario = || {
        let mut l = Finto::vario(500, 90, 31337);
        for (k, c) in l.cards.iter_mut().enumerate() {
            let p = &mut c.spettro.polarity;
            *p = p.abs() * if k < 250 { 1 } else { -1 };
            // the terms that give a sign to a scan that has none (read with the feature `cv-extra`)
            c.extra.cv_params.clear();
            c.extra.params.retain(|p| p.0 != "cv:MS:1000130");
        }
        l
    };
    let make = |hr: bool| {
        let mut l = vario();
        for c in &mut l.cards {
            c.extra.sim = false;
            if !hr {
                c.spettro.filter = c.spettro.filter.replace("FTMS", "ITMS");
                c.extra.params.retain(|p| p.0 != "opentfraw.resolution");
            }
        }
        l
    };
    let mut compared = 0;
    for hr in [true, false] {
        let mut r = routes(&mut make(hr));
        let open = || -> mzlab_core::Result<Box<dyn Reader>> { Ok(Box::new(make(hr))) };
        for q in [
            "mz=110.5,100,700.25,12345.6&rt=0.5,1.5",
            "mz=110.5,300&rt=0.2,0.9&da=0.02&mz_offset=0.013",
            "mz=110.5&rt=1,2&ms_level=2&mz_offset=0&min_sn=2&min_points=2",
            "mz=110.5&rt=1,2&ms_level=7",
        ] {
            let ask = Question::of(&Query::parse(q)).unwrap();
            for pol in [None, Some(1), Some(-1)] {
                r.pol = pol;
                let want = r.raw_xic(&ask).unwrap();
                for threads in [1, 4] {
                    let got = direct(&open, 0, &ask, pol, threads, None).unwrap().unwrap();
                    assert_eq!(got.members, want.members, "{q} {pol:?}");
                    assert_eq!(got.rows, want.rows, "{q} {pol:?}");
                    compared += got.rows.len();
                }
            }
        }
        for q in [
            "mz=110.5&rt=1,2&ions=1",
            "mz=110.5&rt=1,2&mz_offset=auto:110.5",
        ] {
            let ask = Question::of(&Query::parse(q)).unwrap();
            assert!(
                direct(&open, 0, &ask, None, 2, None).unwrap().is_none(),
                "{q}"
            );
        }
    }
    assert!(compared >= 80, "{compared}");
    let mixed = || -> mzlab_core::Result<Box<dyn Reader>> { Ok(Box::new(vario())) };
    let mut r = routes(&mut vario());
    let survey = Question::of(&Query::parse("mz=110.5&rt=0.5,1.5")).unwrap();
    assert!(direct(&mixed, 0, &survey, None, 2, None).unwrap().is_none());
    assert!(!r.raw_xic(&survey).unwrap().rows.is_empty());
    let ms2 = Question::of(&Query::parse("mz=110.5&rt=1,2&ms_level=2")).unwrap();
    let got = direct(&mixed, 0, &ms2, None, 2, None).unwrap().unwrap();
    assert_eq!(got.rows, r.raw_xic(&ms2).unwrap().rows);
    let switching =
        || -> mzlab_core::Result<Box<dyn Reader>> { Ok(Box::new(Finto::vario(500, 90, 31337))) };
    let direct_of = |pol| direct(&switching, 0, &ms2, pol, 2, None).unwrap();
    assert!(direct_of(None).is_none() && direct_of(Some(1)).is_some());
}

/// A DIA run read before its index: the MS2 trace over all windows is one point per cycle, which only the index makes, so the scans read alone give
/// nothing of it.
#[test]
fn the_ms2_trace_of_a_dia_run_waits_for_the_index() {
    use fake_reader::Card;
    use mzlab_core::mzml::Spectrum;
    use mzlab_core::mzmlwrite::SpectrumExtra;
    use mzlab_core::rawxic::{reader::direct, Ask as Question};
    use mzlab_core::routes::Query;
    let dia = || {
        let cards = (0..32usize).map(|k| {
            let centre = (k % 4).checked_sub(1).map(|w| 412.5 + 25.0 * w as f64);
            let spettro = Spectrum {
                index: k,
                id: format!("scan={}", k + 1),
                level: 1 + u8::from(centre.is_some()),
                rt: k as f64 * 0.01,
                polarity: 1,
                precursor: centre,
                mz: vec![150.0, 300.0],
                intensity: vec![100.0, 10.0],
                ..Default::default()
            };
            let extra = SpectrumExtra {
                iso_half: centre.map(|_| 12.5),
                ..Default::default()
            };
            Card { spettro, extra }
        });
        Finto::from_sheets(cards.collect())
    };
    let open = || -> mzlab_core::Result<Box<dyn Reader>> { Ok(Box::new(dia())) };
    for (level, answered) in [(1, true), (2, false)] {
        let q = format!("mz=150&rt=0,1&ms_level={level}");
        let ask = Question::of(&Query::parse(&q)).unwrap();
        let got = direct(&open, 0, &ask, None, 2, None).unwrap();
        assert_eq!(got.is_some(), answered, "level {level}");
    }
    let (mut r, mut l) = (routes(&mut dia()), dia());
    assert_eq!(r.xic_raw(150.0, 0.1, 2).unwrap().0.len(), 8);
    let ask = Ask {
        windows: vec![(150.0, 0.1)],
        level: 2,
        pol: None,
    };
    let t = whole(&mut l, &ask, 5);
    assert!(t.needs_index());
    assert_eq!(t.answer(true, 32), [0.0, 32.0, 32.0, 0.0]);
}
