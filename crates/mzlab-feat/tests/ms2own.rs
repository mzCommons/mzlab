//! A row takes only the MS2 scans that isolated its ion (`ms2own`): a neighbour inside the isolation window gets no spectrum in the exports, and the page shows
//! it as the scan of a co-isolated ion. Invented files: MS1 surveys with every ion, MS2 scans whose first fragment tells which scan it was.

use mzlab_core::idxread::Index;
use mzlab_core::json::{parse, Value};
use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};
use mzlab_core::upload::prepare;
use mzlab_feat::export::Ctx;
use mzlab_feat::export_ms::{mgf, rows_to, Ms2};
use mzlab_feat::ms2spec::{spectra_with, SpecInfo, SpecOpts};
use mzlab_feat::row;
use mzlab_feat::samples::propose;
use mzlab_feat::table::{Aligned, RowQ, CELL_DETECTED};

/// The ion the instrument picked, and rows its window of ±0.8 holds too.
const ION: f64 = 285.0790;
const NEAR: [f64; 3] = [285.0430, 285.0567, 285.1006];
const M1: f64 = ION + 1.00335;

/// An MS2 scan: time, isolated ion, its window, first fragment, intensity.
type Ms2Scan = (f64, f64, Option<(f64, f64)>, f64, f32);

fn around(p: f64, half: f64) -> Option<(f64, f64)> {
    Some((p - half, p + half))
}

/// The index of a file with a survey before every MS2 scan; `hr` false is a unit-resolution file.
fn file(name: &str, hr: bool, scans: &[Ms2Scan]) -> Index<Vec<u8>> {
    let mut w = MzmlWriter::new(
        Vec::new(),
        &Header {
            run: name.into(),
            ..Default::default()
        },
    )
    .unwrap();
    w.open_spectra(2 * scans.len()).unwrap();
    let kind = if hr { "FTMS" } else { "ITMS" };
    for (i, &(rt, p, _, frag, y)) in scans.iter().enumerate() {
        let survey = Spectrum {
            index: 2 * i,
            id: format!("scan={}", 2 * i + 1),
            level: 1,
            rt: rt - 0.001,
            polarity: 1,
            filter: format!("{kind} + p ESI Full ms [100.0000-900.0000]"),
            mz: vec![200.1, 285.0790, 400.2],
            intensity: vec![10.0, 1e6, 10.0],
            ..Default::default()
        };
        w.spectrum(&survey).unwrap();
        let ms2 = Spectrum {
            index: 2 * i + 1,
            id: format!("scan={}", 2 * i + 2),
            level: 2,
            rt,
            polarity: 1,
            filter: "+ c ESI Full ms2".into(),
            precursor: Some(p),
            mz: vec![frag, 200.0],
            intensity: vec![y, y / 2.0],
            ..Default::default()
        };
        w.spectrum(&ms2).unwrap();
    }
    w.close_spectra().unwrap();
    let bytes = w.finish().unwrap();
    let p = prepare(&mut bytes.clone(), bytes.len() as u64, name).unwrap();
    let idx = build_mzml_to_vec(&p.table, &bytes, 64 << 20).unwrap().0;
    let n = idx.len() as u64;
    let mut ix = Index::open(idx, n).unwrap();
    assert_eq!(ix.hr1(), hr);
    let table = std::sync::Arc::make_mut(&mut ix.scans);
    for (i, s) in scans.iter().enumerate() {
        table[2 * i + 1].iso = s.2;
    }
    ix
}

/// A table of the rows `mz`, all with a peak at 4.9-5.1 min in each of `n` files and their purest MS2 in file 0.
fn table(mz: &[f64], n: usize) -> Aligned {
    let mut t = Aligned::with_capacity(n, mz.len());
    for &m in mz {
        t.mz.push(m);
        t.rt.push(5.0);
        for _ in 0..n {
            t.area.push(1e6);
            t.height.push(1e5);
            t.apex_rt.push(5.0);
            t.width.push(0.2);
            t.state.push(CELL_DETECTED);
        }
        t.meta.push(&RowQ {
            rt_lo: 4.9,
            rt_hi: 5.1,
            ms2_file: 0,
            ..RowQ::NONE
        });
    }
    t
}

type Files<'a> = &'a dyn Fn(usize) -> Index<Vec<u8>>;

/// The first fragment of the spectrum of every row (`None`: no spectrum), the summary and the MGF.
fn run(t: &Aligned, files: Files, consensus: bool) -> (Vec<Option<f64>>, SpecInfo, String) {
    let names: Vec<(String, String)> = (0..t.n_files)
        .map(|k| (format!("f{k}.mzML"), "00".repeat(32)))
        .collect();
    let s = propose(&names);
    let c = Ctx {
        table: t,
        samples: &s,
        view: None,
        table_sha256: "ab",
        polarity: 1,
    };
    let o = SpecOpts {
        consensus,
        ..Default::default()
    };
    let (v, info) = spectra_with(&c, &mut |k| Ok(files(k)), &o, &[]).unwrap();
    let text = mgf(&c, &v);
    let first = |m: &Option<Ms2>| m.as_ref().map(|m| m.mz[0]);
    (v.iter().map(first).collect(), info, text)
}

/// The MS2 of a row for the page.
fn page(t: &Aligned, files: Files, id: u32) -> Value {
    let names: Vec<(String, String)> = (0..t.n_files)
        .map(|k| (format!("f{k}.mzML"), "00".repeat(32)))
        .collect();
    let look = row::look("", 5.0);
    let text = row::traces(t, &propose(&names), id, |k| Ok(files(k)), look).unwrap();
    parse(text.as_bytes()).unwrap().get("ms2").cloned().unwrap()
}

#[test]
fn a_neighbour_in_the_window_gets_no_spectrum() {
    let files = |_: usize| file("a", true, &[(5.0, ION, around(ION, 0.8), 110.0, 1e5)]);
    let t = table(&[NEAR[0], NEAR[1], ION + 0.0004, NEAR[2]], 1);
    for consensus in [false, true] {
        let (got, info, text) = run(&t, &files, consensus);
        assert_eq!(
            got,
            [None, None, Some(110.0), None],
            "consensus {consensus}"
        );
        assert_eq!(info.coisolated, 3);
        // the precursor is the m/z of the row, so the mass error of a hit is the one of the row
        assert!(text.contains("FEATURE_ID=3\nPEPMASS=285.0794\n"), "{text}");
        assert_eq!(text.matches("BEGIN IONS").count(), 1);
    }
    let own = page(&t, &files, 3);
    assert_eq!(own.get("own").unwrap().bool(), Some(true));
    let other = page(&t, &files, 2);
    assert_eq!(other.get("own").unwrap().bool(), Some(false));
    assert!((other.get("prec").unwrap().f64().unwrap() - ION).abs() < 1e-3);
    assert!(!other.get("mz").unwrap().arr().is_empty(), "still shown");
}

/// The survey scans of `ix` as a time-of-flight analyzer took them.
fn tof(mut ix: Index<Vec<u8>>) -> Index<Vec<u8>> {
    for s in std::sync::Arc::make_mut(&mut ix.scans) {
        s.an = Some("TOFMS".into());
    }
    ix
}

#[test]
fn a_time_of_flight_pick_that_is_off_is_still_the_ion_of_the_row() {
    let off = ION - 0.012;
    let scans = [(5.0, off, around(off, 0.8), 110.0, 1e5)];
    let t = table(&[ION, NEAR[1]], 1);
    let got = |f: Files| run(&t, f, false).0;
    assert_eq!(
        got(&|_| tof(file("a", true, &scans))),
        [Some(110.0), Some(110.0)]
    );
    assert_eq!(got(&|_| file("a", true, &scans)), [None, None]);
    // a pick that agrees comes before one that is only close
    let both = [scans[0], (5.02, ION, around(ION, 0.8), 120.0, 1e4)];
    assert_eq!(got(&|_| tof(file("a", true, &both)))[0], Some(120.0));
}

#[test]
fn of_two_ions_in_one_window_each_takes_its_own_scan() {
    let b = NEAR[2];
    let scans = [
        (4.98, ION, around(ION, 0.8), 110.0, 1e4),
        (5.0, b, around(b, 0.8), 120.0, 1e6),
    ];
    let files = |_: usize| file("a", true, &scans);
    let (got, info, _) = run(&table(&[ION, b], 1), &files, false);
    assert_eq!(
        got,
        [Some(110.0), Some(120.0)],
        "not the strongest of the two"
    );
    assert_eq!(info.coisolated, 0);
}

#[test]
fn a_scan_of_the_isotope_peak_counts_when_the_ion_has_none() {
    let iso = (5.0, M1, around(M1, 1.5), 130.0, 1e6);
    let mono = (4.98, ION, around(ION, 1.5), 110.0, 1e4);
    let t = table(&[ION, M1], 1);
    let only = |_: usize| file("a", true, &[iso]);
    assert_eq!(run(&t, &only, false).0, [Some(130.0), Some(130.0)]);
    let both = |_: usize| file("a", true, &[mono, iso]);
    assert_eq!(run(&t, &both, false).0, [Some(110.0), Some(130.0)]);
    // the row of the isotope peak is not the ion of a scan of the monoisotopic one
    let first = |_: usize| file("a", true, &[mono]);
    assert_eq!(run(&t, &first, false).0, [Some(110.0), None]);
}

#[test]
fn the_library_search_is_told_of_a_window_with_an_isotope_peak() {
    let rows = |half: f64, consensus: bool| {
        let scans = [
            (4.98, ION, around(ION, half), 110.0, 1e4),
            (5.02, ION, around(ION, half + 0.1), 110.0, 1e3),
        ];
        let t = table(&[ION], 1);
        let s = propose(&[("f0.mzML".to_string(), "00".repeat(32))]);
        let c = Ctx {
            table: &t,
            samples: &s,
            view: None,
            table_sha256: "ab",
            polarity: 1,
        };
        let o = SpecOpts {
            consensus,
            ..Default::default()
        };
        let v = spectra_with(&c, &mut |_| Ok(file("a", true, &scans)), &o, &[]).unwrap();
        let mut text = String::new();
        rows_to(&c, &v.0, false, &mut |t| text.push_str(t));
        // FBMN reads the other file: it has no such line
        assert!(!mgf(&c, &v.0).contains("ISOLATION"));
        text
    };
    assert!(!rows(0.8, false).contains("ISOLATION"));
    let line = format!("ISOLATION_WINDOW={:.4} {:.4}\n", ION - 1.5, ION + 1.5);
    for consensus in [false, true] {
        assert!(rows(1.5, consensus).contains(&line), "{consensus}");
    }
}

#[test]
fn another_file_gives_the_spectrum_when_the_first_isolated_a_neighbour() {
    let files = |k: usize| match k {
        0 => file("a", true, &[(5.0, ION, around(ION, 0.8), 110.0, 1e6)]),
        1 => file(
            "b",
            true,
            &[(5.0, NEAR[2], around(NEAR[2], 0.8), 120.0, 1e4)],
        ),
        _ => file(
            "c",
            true,
            &[(5.0, NEAR[2], around(NEAR[2], 0.8), 125.0, 1e5)],
        ),
    };
    let t = table(&[ION, NEAR[2]], 3);
    let (got, info, _) = run(&t, &files, false);
    assert_eq!(
        got,
        [Some(110.0), Some(125.0)],
        "the strongest of the others"
    );
    assert_eq!(info.coisolated, 0);
    let ms2 = page(&t, &files, 2);
    assert_eq!(ms2.get("file").unwrap().str(), Some("f2.mzML"));
    assert_eq!(ms2.get("own").unwrap().bool(), Some(true));
}

#[test]
fn a_file_with_no_window_follows_the_same_rule() {
    let files = |_: usize| file("a", true, &[(5.0, ION, None, 110.0, 1e5)]);
    let (got, _, _) = run(&table(&[NEAR[1], ION], 1), &files, false);
    assert_eq!(got, [None, Some(110.0)]);
}

#[test]
fn a_target_typed_with_few_digits_still_finds_its_row() {
    let files = |_: usize| file("a", true, &[(5.0, 285.08, around(285.08, 0.8), 110.0, 1e5)]);
    // 4 mDa from the typed value: inside its last digit, outside 10 ppm
    let (got, _, _) = run(&table(&[NEAR[1], 285.0758], 1), &files, false);
    assert_eq!(got, [None, Some(110.0)]);
}

#[test]
fn unit_resolution_and_dia_windows_keep_the_window_alone() {
    let unit = |_: usize| file("a", false, &[(5.0, 285.1, around(285.1, 0.5), 110.0, 1e5)]);
    assert_eq!(run(&table(&[285.3], 1), &unit, false).0, [Some(110.0)]);
    // ten windows of 25 Da, cycled three times
    let mut scans: Vec<Ms2Scan> = Vec::new();
    for c in 0..3 {
        for w in 0..10 {
            let p = 212.5 + 25.0 * f64::from(w);
            let rt = 4.95 + 0.04 * f64::from(c) + 0.003 * f64::from(w);
            scans.push((rt, p, around(p, 12.5), 100.0 + f64::from(w), 1e5));
        }
    }
    let dia = |_: usize| file("a", true, &scans);
    let (got, _, text) = run(&table(&[ION], 1), &dia, false);
    assert_eq!(got, [Some(103.0)]);
    assert!(
        text.contains("PEPMASS=285.0790\n"),
        "not the centre of the window"
    );
}

#[test]
fn measured_hr_ions_near_rounded_mz_do_not_match_neighbours() {
    for (p, neighbour) in [
        (300.0004, 300.4004),
        (300.10005, 300.14505),
        (300.210005, 300.214905),
        (300.0, 300.4),
        (300.1, 300.145),
    ] {
        let files = |_: usize| file("a", true, &[(5.0, p, around(p, 0.8), 110.0, 1e5)]);
        let (got, info, _) = run(&table(&[neighbour], 1), &files, false);
        assert_eq!(got, [None], "p={p} must not match neighbour {neighbour}");
        assert_eq!(info.coisolated, 1, "p={p} neighbour {neighbour}");
    }
    // When the scan filter records a picked peak (`path`), an exact 2-decimal m/z is still a measured value.
    let picked = |_: usize| {
        let mut ix = file("a", true, &[(5.0, 285.08, around(285.08, 0.8), 110.0, 1e5)]);
        std::sync::Arc::make_mut(&mut ix.scans)[1].path = Some(vec![(285.08, "hcd".into(), 30.0)]);
        ix
    };
    let (got, info, _) = run(&table(&[285.0758], 1), &picked, false);
    assert_eq!(got, [None]);
    assert_eq!(info.coisolated, 1);
}

#[test]
fn negative_mode_accepts_unknown_polarity_ms2_scan() {
    for pol in [-1_i8, 1_i8] {
        let mut w = MzmlWriter::new(
            Vec::new(),
            &Header {
                run: "unk_pol".into(),
                ..Default::default()
            },
        )
        .unwrap();
        w.open_spectra(2).unwrap();
        let sign = if pol < 0 { "-" } else { "+" };
        let survey = Spectrum {
            index: 0,
            id: "scan=1".into(),
            level: 1,
            rt: 4.999,
            polarity: pol,
            filter: format!("FTMS {sign} p ESI Full ms [100.0000-900.0000]"),
            mz: vec![200.1, ION, 400.2],
            intensity: vec![10.0, 1e6, 10.0],
            ..Default::default()
        };
        w.spectrum(&survey).unwrap();
        let ms2 = Spectrum {
            index: 1,
            id: "scan=2".into(),
            level: 2,
            rt: 5.0,
            polarity: 0,
            filter: "c ESI Full ms2".into(),
            precursor: Some(ION),
            mz: vec![110.0, 200.0],
            intensity: vec![1e5, 5e4],
            ..Default::default()
        };
        w.spectrum(&ms2).unwrap();
        w.close_spectra().unwrap();
        let bytes = w.finish().unwrap();
        let p = prepare(&mut bytes.clone(), bytes.len() as u64, "unk_pol").unwrap();
        let idx = build_mzml_to_vec(&p.table, &bytes, 64 << 20).unwrap().0;
        let n = idx.len() as u64;
        let mut ix = Index::open(idx, n).unwrap();
        assert_eq!(ix.scans[1].polarity, 0, "keys={:?}", ix.keys);
        std::sync::Arc::make_mut(&mut ix.scans)[1].iso = around(ION, 0.8);

        let t = table(&[ION], 1);
        let names = vec![("f0.mzML".into(), "00".repeat(32))];
        let s = propose(&names);
        let c = Ctx {
            table: &t,
            samples: &s,
            view: None,
            table_sha256: "ab",
            polarity: pol,
        };
        let mut slot = Some(ix);
        let (v, info) = spectra_with(
            &c,
            &mut |_| Ok(slot.take().unwrap()),
            &SpecOpts::default(),
            &[],
        )
        .unwrap();
        assert_eq!(v.len(), 1, "pol={pol}");
        assert_eq!(v[0].as_ref().map(|m| m.mz[0]), Some(110.0), "pol={pol}");
        assert_eq!(info.coisolated, 0, "pol={pol}");
    }
}

/// Two isomers 0.15 min apart with peaks that overlap: the apexes of the rows and the edges of their peaks.
fn isomers() -> Aligned {
    let mut t = table(&[ION, ION + 0.0002], 1);
    for (r, (rt, lo, hi)) in [(5.0, 4.8, 5.3), (5.15, 4.9, 5.4)].into_iter().enumerate() {
        t.rt[r] = rt;
        t.apex_rt[r] = rt as f32;
        (t.meta.rt_lo[r], t.meta.rt_hi[r]) = (lo, hi);
    }
    t
}

#[test]
fn of_two_isomers_each_takes_the_scan_at_its_apex() {
    let t = isomers();
    let scan = |rt: f64, frag: f64, y: f32| (rt, ION, around(ION, 0.8), frag, y);
    // the intense isomer elutes first or last: the other keeps its own weak scan
    for (a, b) in [(1e6, 1e4), (1e4, 1e6)] {
        let files = |_: usize| file("a", true, &[scan(5.01, 110.0, a), scan(5.14, 120.0, b)]);
        for consensus in [false, true] {
            let (got, ..) = run(&t, &files, consensus);
            assert_eq!(got, [Some(110.0), Some(120.0)], "consensus {consensus}");
        }
        let first = |id: u32| page(&t, &files, id).get("mz").unwrap().arr()[0].f64();
        assert_eq!((first(1), first(2)), (Some(110.0), Some(120.0)));
    }
    // one scan, at the apex of the first: the second has none of its own, and the page still shows it
    let one = |_: usize| file("a", true, &[scan(5.01, 110.0, 1e6)]);
    assert_eq!(run(&t, &one, false).0, [Some(110.0), None]);
    assert_eq!(page(&t, &one, 2).get("own").unwrap().bool(), Some(false));
    // an isomer that is not in the file takes nothing
    let mut alone = isomers();
    alone.area[0] = 0.0;
    assert_eq!(run(&alone, &one, false).0[1], Some(110.0));
}

#[test]
fn two_isomers_of_a_file_that_drifts_keep_their_own_scans() {
    // the file is 0.6 min late: more than a peak
    let mut t = isomers();
    for rt in &mut t.apex_rt {
        *rt += 0.6;
    }
    let scan = |rt: f64, frag: f64, y: f32| (rt, ION, around(ION, 0.8), frag, y);
    let files = |_: usize| file("a", true, &[scan(5.61, 110.0, 1e6), scan(5.74, 120.0, 1e4)]);
    for consensus in [false, true] {
        let (got, ..) = run(&t, &files, consensus);
        assert_eq!(got, [Some(110.0), Some(120.0)], "consensus {consensus}");
    }
    let first = |id: u32| page(&t, &files, id).get("mz").unwrap().arr()[0].f64();
    assert_eq!((first(1), first(2)), (Some(110.0), Some(120.0)));
}
