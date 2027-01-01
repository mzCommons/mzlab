//! FAIMS cycles: which surveys make one, and what the view of them gives. Invented values.

use super::*;
use crate::mzidx::build_mzml_to_vec;
use crate::mzml::Spectrum;
use crate::mzmlwrite::{Header, MzmlWriter, SpectrumExtra};
use crate::routes::{Query, Routes};
use crate::upload::prepare;

fn index(filters: &[&str]) -> Index<Vec<u8>> {
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_spectra(filters.len()).unwrap();
    for (i, f) in filters.iter().enumerate() {
        let s = Spectrum {
            index: i,
            id: format!("controllerType=0 controllerNumber=1 scan={}", i + 1),
            level: 1,
            rt: i as f64,
            polarity: 1,
            filter: (*f).into(),
            mz: vec![200.0, 300.0 + i as f64],
            intensity: vec![10.0, 100.0 + i as f32],
            ..Default::default()
        };
        w.spectrum(&s).unwrap();
    }
    w.close_spectra().unwrap();
    let bytes = w.finish().unwrap();
    let p = prepare(&mut bytes.clone(), bytes.len() as u64, "run").unwrap();
    let ix = build_mzml_to_vec(&p.table, &bytes, 64 << 20).unwrap().0;
    let size = ix.len() as u64;
    Index::open(ix, size).unwrap()
}

const A: &str = "FTMS + p NSI cv=-45.00 Full ms [150.0000-1500.0000]";
const B: &str = "FTMS + p NSI cv=-65.00 Full ms [150.0000-1500.0000]";
const SIM: &str = "FTMS + p NSI cv=-65.00 SIM ms [400.0000-410.0000]";
const NONE: &str = "FTMS + p NSI Full ms [150.0000-1500.0000]";

#[test]
fn a_cycle_is_one_survey_with_the_signal_of_all_its_scans() {
    let mut ix = index(&[A, B, A, B, A]);
    let own = ix.own_of(1, Some(1)).unwrap();
    let si = ix.survey_of(Some(1)).unwrap();
    assert_eq!(ix.survey_of(Some(1)), Some(si));
    assert!(ix.sections[si].joins() && !ix.sections[own].joins());
    assert_eq!(ix.survey_places(Some(1)), Some(vec![0, 0, 1, 1, 2]));
    let a = ix.arrays(si).unwrap().clone();
    assert_eq!(a.rt, [0.5, 2.5, 4.0]);
    assert_eq!(a.scan_ids, [0, 2, 4]);
    assert_eq!(a.bp_mz, [301.0, 303.0, 304.0]);
    assert_eq!(a.sumint, [221.0, 225.0, 114.0]);
    let y = {
        let (lo, hi) = (
            ix.search(si, 199.0, false).unwrap(),
            ix.search(si, 201.0, true).unwrap(),
        );
        ix.sum_window(si, lo, hi).unwrap()
    };
    assert_eq!(y, [20.0, 20.0, 10.0]);
    assert_eq!(ix.arrays(own).unwrap().rt.len(), 5);
}

#[test]
fn one_voltage_none_or_another_kind_of_survey_joins_nothing() {
    for f in [[A, A, A, A], [NONE, NONE, NONE, NONE], [A, NONE, A, NONE]] {
        let mut ix = index(&f);
        assert_eq!(ix.survey_of(Some(1)), ix.own_of(1, Some(1)), "{f:?}");
        assert_eq!(ix.survey_places(Some(1)), None);
    }
}

#[test]
fn a_voltage_that_comes_back_starts_a_cycle() {
    let mut ix = index(&[A, A, B, B, A, NONE]);
    ix.survey_of(Some(1)).unwrap();
    assert_eq!(ix.survey_places(Some(1)), Some(vec![0, 1, 1, 2, 2, 3]));
}

#[test]
fn close_peaks_become_one_and_the_others_stay() {
    let (mut mz, mut it) = (
        vec![200.0, 200.0004, 200.01, 300.0],
        vec![1.0, 3.0, 5.0, 0.0],
    );
    merge_close(&mut mz, &mut it);
    assert_eq!(it, [4.0, 5.0, 0.0]);
    assert!((mz[0] - 200.0003).abs() < 1e-9 && mz[1..] == [200.01, 300.0]);
}

#[test]
fn a_decoded_run_joins_as_its_index_does() {
    let scan = |k: usize, f: &str, mz: Vec<f64>| Spectrum {
        index: k,
        level: 1,
        rt: k as f64,
        polarity: 1,
        filter: f.into(),
        intensity: vec![5.0; mz.len()],
        mz,
        ..Default::default()
    };
    let mut run = Run {
        spectra: vec![
            scan(0, A, vec![200.0, 400.0]),
            scan(1, B, vec![200.0, 300.0]),
            scan(2, A, vec![200.0]),
        ],
        ..Run::default()
    };
    join_run(&mut run);
    let left: Vec<&Spectrum> = run.spectra.iter().filter(|s| s.level == 1).collect();
    assert_eq!(left.len(), 2);
    assert_eq!((left[0].index, left[0].rt), (0, 0.5));
    assert_eq!(left[0].mz, [200.0, 300.0, 400.0]);
    assert_eq!(left[0].intensity, [10.0, 5.0, 5.0]);
    assert_eq!((left[1].index, left[1].rt), (2, 2.0));
}

#[test]
fn sim_scans_that_take_turns_with_full_scans_are_not_surveys() {
    let turn = [NONE, SIM, NONE, SIM, NONE, SIM];
    let mut ix = index(&turn);
    let own = ix.own_of(1, Some(1)).unwrap();
    let si = ix.survey_of(Some(1)).unwrap();
    assert_eq!(ix.arrays(si).unwrap().scan_ids, [0, 2, 4]);
    assert_eq!(ix.arrays(own).unwrap().scan_ids.len(), 6);
    // a SIM scan stands at the survey before it
    assert_eq!(ix.survey_places(Some(1)), Some(vec![0, 0, 1, 1, 2, 2]));
    let mut run = Run::default();
    for (i, f) in turn.iter().enumerate() {
        run.spectra.push(Spectrum {
            index: i,
            level: 1,
            polarity: 1,
            filter: (*f).into(),
            mz: vec![200.0],
            intensity: vec![1.0],
            ..Default::default()
        });
    }
    join_run(&mut run);
    let left: Vec<usize> = (run.spectra.iter())
        .filter(|s| s.level == 1)
        .map(|s| s.index)
        .collect();
    assert_eq!(left, [0, 2, 4]);
    // a full scan and a SIM scan of two voltages are no cycle: each full scan stays a survey, at its own time
    let mut ix = index(&[A, SIM, A, SIM]);
    let si = ix.survey_of(Some(1)).unwrap();
    assert!(!ix.sections[si].joins());
    let a = ix.arrays(si).unwrap();
    assert_eq!(
        (a.scan_ids.as_slice(), a.rt.as_slice()),
        (&[0, 2][..], &[0.0, 2.0][..])
    );
    // the cycles of voltages are still joined, and SIM scans in a stretch of their own stay
    let mut ix = index(&[A, B, SIM, A, B, SIM]);
    let si = ix.survey_of(Some(1)).unwrap();
    assert_eq!(ix.arrays(si).unwrap().scan_ids, [0, 3]);
    let mut ix = index(&[NONE, NONE, NONE, SIM, SIM, SIM]);
    assert_eq!(ix.survey_of(Some(1)), ix.own_of(1, Some(1)));
}

const LOW: &str = "FTMS + p NSI SIM ms [400.0000-405.0000, 550.0000-555.0000]";
const HIGH: &str = "FTMS + p NSI SIM ms [554.5000-559.5000]";
const WIDE: &str = "FTMS + p NSI SIM ms [500.0000-560.0000]";

fn how(filters: &[&str]) -> usize {
    let all: Vec<(&str, i8)> = filters.iter().map(|f| (*f, 1)).collect();
    cycles(&all).1
}

#[test]
fn mass_ranges_in_turn_make_a_cycle() {
    // the two ranges share half a unit
    assert_eq!(how(&[LOW, HIGH, LOW, HIGH, LOW]), 3);
    let halves = [NONE, "FTMS + p NSI Full ms [1500.0000-3000.0000]"];
    assert_eq!(how(&halves.repeat(4)), 4);
    let mut ix = index(&[LOW, HIGH, LOW, HIGH]);
    let si = ix.survey_of(Some(1)).unwrap();
    assert_eq!(ix.arrays(si).unwrap().rt, [0.5, 2.5]);
    assert_eq!(
        ix.trace_adds(1, Some(1)),
        ",\"mass_ranges\":[\"400.0000-405.0000, 550.0000-555.0000\",\"554.5000-559.5000\"]"
    );
}

#[test]
fn ranges_that_follow_each_other_or_overlap_stay_apart() {
    // stretches of the run: only the two scans at the border could join
    assert_eq!(how(&[LOW, LOW, LOW, HIGH, HIGH, HIGH]), 6);
    // both scans measure the same ions
    assert_eq!(how(&[LOW, WIDE, LOW, WIDE]), 4);
    // another kind of scan, and no range at all
    assert_eq!(how(&[NONE, HIGH, NONE, HIGH]), 4);
    assert_eq!(how(&["MS1 TOF"; 4]), 4);
    // product ions: a range is not a reason to join
    let ms2 = [
        "ITMS + c Full ms2 300.0@cid30 [50.0-100.0]",
        "ITMS + c Full ms2 300.0@cid30 [200.0-300.0]",
    ];
    let all: Vec<(&str, i8)> = ms2.repeat(3).into_iter().map(|f| (f, 1)).collect();
    assert_eq!(cycles_of(2, &all), None);
}

/// A run of `cycles` cycles: one survey, then an MS2 scan for each window (centre, 25 m/z wide). Only the window at 437.5 holds the fragment at
/// m/z 150, whose height in cycle `c` is `100 * (c + 1)`.
fn windowed(cycles: usize, centres: &[f64]) -> Routes<Vec<u8>> {
    traps(cycles, centres, false)
}

/// `windowed` with the MS2 scans named as a SCIEX names them, `EPI`, and (`filled`) a fill time of its own for each, as a QTRAP trap has.
fn traps(cycles: usize, centres: &[f64], filled: bool) -> Routes<Vec<u8>> {
    let per = centres.len() + 1;
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_spectra(cycles * per).unwrap();
    for i in 0..cycles * per {
        let (c, k) = (i / per, i % per);
        let centre = k.checked_sub(1).map(|k| centres[k]);
        let frag = if centre == Some(437.5) {
            100.0 * (c + 1) as f32
        } else {
            0.0
        };
        let s = Spectrum {
            index: i,
            id: format!("scan={}", i + 1),
            level: 1 + u8::from(k > 0),
            rt: i as f64,
            polarity: 1,
            precursor: centre,
            mz: vec![150.0, 300.0],
            intensity: vec![frag, 10.0],
            ..Default::default()
        };
        let extra = SpectrumExtra {
            iso_half: centre.map(|_| 12.5),
            ce: centre.map(|_| 30.0),
            params: centre
                .map(|_| (crate::wiff::modes::SCAN_TYPE_PARAM.into(), "EPI".into()))
                .into_iter()
                .collect(),
            fill_ms: (filled && centre.is_some()).then_some(1.0 + i as f64),
            ..Default::default()
        };
        w.spectrum_with(&s, &extra).unwrap();
    }
    w.close_spectra().unwrap();
    let bytes = w.finish().unwrap();
    let p = prepare(&mut bytes.clone(), bytes.len() as u64, "run").unwrap();
    let ix = build_mzml_to_vec(&p.table, &bytes, 64 << 20).unwrap().0;
    let size = ix.len() as u64;
    Routes::new(Index::open(ix, size).unwrap())
}

#[test]
fn the_ms2_trace_of_a_dia_run_has_a_point_per_cycle() {
    let mut r = windowed(6, &[412.5, 437.5, 462.5]);
    let (rt, y) = r.xic_raw(150.0, 0.01, 2).unwrap();
    assert_eq!(rt, [2.0, 6.0, 10.0, 14.0, 18.0, 22.0]);
    assert_eq!(y, [100.0, 200.0, 300.0, 400.0, 500.0, 600.0]);
    assert_eq!(
        r.sweep_traces(&[150.0], &[0.01], 2, None).unwrap()[0],
        r.xic(150.0, 0.01, 2).unwrap()
    );
    assert_eq!(r.idx.trace_adds(2, None), ",\"isolation_windows\":3");
    let tic = r.chrom_raw(&Query::parse("level=2&kind=tic")).unwrap();
    assert_eq!(tic.unwrap().0, rt);
    // one precursor keeps the scans of its window
    let one = r.chrom_raw(&Query::parse("level=2&kind=tic&prec=437.5"));
    let (rt, y) = one.unwrap().unwrap();
    assert_eq!(rt, [2.0, 6.0, 10.0, 14.0, 18.0, 22.0]);
    assert_eq!(y, [110.0, 210.0, 310.0, 410.0, 510.0, 610.0]);
    let (rt, _) = r
        .chrom_raw(&Query::parse("level=2&kind=tic&prec=462.5"))
        .unwrap()
        .unwrap();
    assert_eq!(rt, [3.0, 7.0, 11.0, 15.0, 19.0, 23.0]);
    // the scan a click on the trace opens is the one of the cycle that has the ion
    let q = Query::parse("level=2&rt=3.0&mz=150&tol=0.01");
    let near = r.handle("/api/nearest_scan", &q).unwrap().unwrap();
    assert!(near.contains("\"sid\":2,"), "{near}");
    // the survey trace is what it was
    assert_eq!(r.xic_raw(300.0, 0.01, 1).unwrap().0.len(), 6);
}

#[test]
fn trap_scans_filled_for_different_times_keep_a_point_each() {
    let mut r = traps(6, &[412.5, 437.5, 462.5], true);
    assert_eq!(r.xic_raw(150.0, 0.01, 2).unwrap().0.len(), 18);
}

#[test]
fn a_run_with_one_window_keeps_a_point_per_scan() {
    let mut r = windowed(6, &[437.5]);
    assert_eq!(r.xic_raw(150.0, 0.01, 2).unwrap().0.len(), 6);
    assert_eq!(r.idx.trace_adds(2, None), "");
}

/// Windows `(low edge, energy)` of the MS2 scans in turn, and the cycle each falls in.
fn turns_of(windows: &[(i64, i64)]) -> Vec<u32> {
    let all: Vec<(Window, i8)> = (windows.iter())
        .map(|&(lo, ce)| (Some((lo, lo + 25, ce)), 1))
        .collect();
    by_window(&all).0
}

#[test]
fn a_cycle_ends_at_a_window_it_already_has() {
    let (a, b, c) = ((400, 30), (425, 30), (450, 30));
    assert_eq!(turns_of(&[a, b, c, a, b, c]), [0, 0, 0, 1, 1, 1]);
    // energies stepped one after the other stay in the cycle, energies that alternate by cycle do not
    let (a2, b2) = ((400, 45), (425, 45));
    assert_eq!(
        turns_of(&[a, a2, b, b2, a, a2, b, b2]),
        [0, 0, 0, 0, 1, 1, 1, 1]
    );
    assert_eq!(turns_of(&[a, b, a2, b2]), [0, 0, 1, 1]);
    // one window is no cycle, and a scan without a window stands alone
    assert_eq!(turns_of(&[a, a2, a, a2]), [0, 1, 2, 3]);
    let w = |lo| (Some((lo, lo + 25, 30)), 1);
    assert_eq!(
        by_window(&[w(400), (None, 1), w(425), w(450)]).0,
        [0, 1, 2, 2]
    );
    assert_eq!(by_window(&[w(400), (w(425).0, -1), w(450)]).0, [0, 1, 2]);
}
