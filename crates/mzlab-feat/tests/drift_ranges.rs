//! A series whose files drift by more than the width of a peak: the RT range of a row holds its RT, and what reads the scans of one file looks for them at the
//! times of that file. Invented values.

use mzlab_core::error::Result;
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_core::json::{parse, Value};
use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};
use mzlab_core::upload::prepare;
use mzlab_feat::export::Ctx;
use mzlab_feat::ms2links::link_text;
use mzlab_feat::ms2spec::{spectra_with, SpecOpts};
use mzlab_feat::recipe::{Mode, Recipe};
use mzlab_feat::row;
use mzlab_feat::rtwarp::{Method, WarpParams};
use mzlab_feat::samples::propose;
use mzlab_feat::series::{align_and_fill, source_sha256};
use mzlab_feat::store::{write_table, Origin};
use mzlab_feat::table::{Aligned, FileFeatures, FLAG_GOOD, ROLE_M};

const FILES: usize = 3;
/// Half width of every peak, min.
const HALF: f64 = 0.05;
/// An ion of every file and one of the last file only.
const ION: (f64, f64) = (300.1, 9.0);
const ALONE: (f64, f64) = (310.2, 11.0);

/// The time at which file `k` shows a compound of `rt` in the first file: up to 0.4 min later.
fn at(k: usize, rt: f64) -> f64 {
    rt * (1.0 + 0.018 * k as f64)
}

fn features(k: usize) -> FileFeatures {
    let mut ions: Vec<(f64, f64)> = (0..40)
        .map(|a| (400.0 + 7.3 * f64::from(a), 1.0 + 0.33 * f64::from(a)))
        .collect();
    ions.push(ION);
    if k == FILES - 1 {
        ions.push(ALONE);
    }
    ions.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut f = FileFeatures {
        dt: 1.0,
        ..FileFeatures::default()
    };
    for (i, (mz, rt)) in ions.into_iter().enumerate() {
        let rt = at(k, rt);
        f.mz.push(mz);
        f.rt.push(rt as f32);
        f.left.push((rt - HALF) as f32);
        f.right.push((rt + HALF) as f32);
        f.apex.push(0);
        f.scan_lo.push(0);
        f.scan_hi.push(0);
        f.area.push(1e7);
        f.height.push(1e6);
        f.npts.push(10);
        f.flags.push(FLAG_GOOD);
        f.iso_group.push(0);
        f.charge.push(1);
        f.shape.push(0.9);
        f.snr.push(50.0);
        f.fwhm.push(5.0);
        f.asym.push(1.0);
        f.gaps.push(0);
        f.qreason.push(0);
        f.ms2_n.push(1);
        f.purity.push(0.5 + 0.1 * k as f32);
        f.area_win.push(1e7);
        f.family_id.push(i as u32 + 1);
        f.role.push(ROLE_M);
        f.alt.push(0);
    }
    f
}

fn recipe() -> Recipe {
    let mut r = Recipe {
        mode: Mode::Ion,
        weak_files: 0,
        fill_gaps: false,
        ..Recipe::default()
    };
    r.align.warp = WarpParams {
        method: Method::Piecewise,
        ..WarpParams::default()
    };
    r
}

fn table() -> Aligned {
    let files: Vec<FileFeatures> = (0..FILES).map(features).collect();
    let none = |_: usize| -> Result<Index<Vec<u8>>> { unreachable!("no filling") };
    align_and_fill(&files, &recipe(), none).unwrap().0
}

fn row_of(t: &Aligned, mz: f64) -> usize {
    (0..t.len()).find(|&r| (t.mz[r] - mz).abs() < 1e-3).unwrap()
}

/// The index of file `k`: a survey and an MS2 of each ion at its apex (first fragment 110 + `k`), and one of the same m/z where the apex would be without
/// the drift (first fragment 190, stronger): it belongs to something else.
fn index(k: usize) -> Vec<u8> {
    let mut ms2 = Vec::new();
    for (mz, rt) in [ION, ALONE] {
        ms2.push((at(k, rt), mz, 110.0 + k as f64, 1e4f32));
        if k > 0 {
            ms2.push((rt, mz, 190.0, 1e6));
        }
    }
    ms2.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_spectra(2 * ms2.len()).unwrap();
    for (i, (rt, mz, frag, y)) in ms2.into_iter().enumerate() {
        let survey = Spectrum {
            index: 2 * i,
            id: format!("scan={}", 2 * i + 1),
            level: 1,
            rt: rt - 0.001,
            polarity: 1,
            filter: "FTMS + p ESI Full ms [100.0000-900.0000]".into(),
            mz: vec![ION.0, ALONE.0],
            intensity: vec![1e6, 1e6],
            ..Default::default()
        };
        w.spectrum(&survey).unwrap();
        let scan = Spectrum {
            index: 2 * i + 1,
            id: format!("scan={}", 2 * i + 2),
            level: 2,
            rt,
            polarity: 1,
            filter: "FTMS + c ESI d Full ms2".into(),
            precursor: Some(mz),
            mz: vec![frag, 200.0],
            intensity: vec![y, y / 2.0],
            ..Default::default()
        };
        w.spectrum(&scan).unwrap();
    }
    w.close_spectra().unwrap();
    let bytes = w.finish().unwrap();
    let name = format!("f{k}");
    let p = prepare(&mut bytes.clone(), bytes.len() as u64, &name).unwrap();
    build_mzml_to_vec(&p.table, &bytes, 64 << 20).unwrap().0
}

fn open(k: usize) -> Index<Vec<u8>> {
    let b = index(k);
    let n = b.len() as u64;
    Index::open(b, n).unwrap()
}

fn names() -> Vec<(String, String)> {
    (0..FILES)
        .map(|k| (format!("f{k}.mzML"), source_sha256(&open(k))))
        .collect()
}

#[test]
fn the_range_of_every_row_holds_its_rt() {
    let t = table();
    assert_eq!(t.len(), 42, "the map puts the drifted peaks in one row");
    for r in 0..t.len() {
        let (lo, hi) = (f64::from(t.meta.rt_lo[r]), f64::from(t.meta.rt_hi[r]));
        assert!(lo < t.rt[r] && t.rt[r] < hi, "{lo} {} {hi}", t.rt[r]);
        assert!((hi - lo - 2.0 * HALF).abs() < 1e-4, "{lo} {hi}");
        for k in 0..FILES {
            let c = t.cell(r, k);
            if t.apex_rt[c].is_nan() {
                continue;
            }
            let (a, (lo, hi)) = (f64::from(t.apex_rt[c]), t.range_in(r, k));
            assert!((a - HALF - lo).abs() < 1e-3 && (a + HALF - hi).abs() < 1e-3);
        }
    }
    // the drift is wider than the peak, also for the row of one file
    let (r, k) = (row_of(&t, ALONE.0), FILES - 1);
    assert!(t.moved(r, k).abs() > 2.0 * HALF, "{}", t.moved(r, k));
    assert_eq!(t.moved(r, 0), 0.0, "no peak there");
}

#[test]
fn an_older_range_without_its_rt_stays_in_the_times_of_the_file() {
    let mut t = table();
    let (r, k) = (row_of(&t, ALONE.0), FILES - 1);
    let apex = at(k, ALONE.1);
    t.meta.rt_lo[r] = (apex - HALF) as f32;
    t.meta.rt_hi[r] = (apex + HALF) as f32;
    let (lo, hi) = t.range_in(r, k);
    assert!(lo < apex && apex < hi && hi - lo < 0.11, "{lo} {hi}");
}

#[test]
fn the_ms2_of_a_row_is_the_one_at_the_time_of_each_file() {
    let t = table();
    let s = propose(&names());
    let c = Ctx {
        table: &t,
        samples: &s,
        view: None,
        table_sha256: "ab",
        polarity: 1,
    };
    for consensus in [false, true] {
        let o = SpecOpts {
            consensus,
            ..Default::default()
        };
        let (v, _) = spectra_with(&c, &mut |k| Ok(open(k)), &o, &[]).unwrap();
        for ion in [ION, ALONE] {
            let got = v[row_of(&t, ion.0)].as_ref().expect("a spectrum");
            assert!(
                got.mz.iter().all(|m| *m < 189.0 || *m > 191.0),
                "consensus {consensus}: {:?}",
                got.mz
            );
        }
    }
    for ion in [ION, ALONE] {
        let id = t.id(row_of(&t, ion.0));
        let text = row::traces(&t, &s, id, |k| Ok(open(k)), row::look("", 5.0)).unwrap();
        let v = parse(text.as_bytes()).unwrap();
        let ms2 = v.get("ms2").unwrap();
        assert_eq!(ms2.get("mz").unwrap().arr()[0].f64(), Some(112.0));
        // the chromatogram of a file is cut around its own peak
        let last = v.get("xic").unwrap().arr()[FILES - 1].get("rt").unwrap();
        let near = |x: &Value| (x.f64().unwrap() - at(FILES - 1, ion.1)).abs() < 0.01;
        assert!(last.arr().iter().any(near), "{text}");
    }
}

#[test]
fn a_scan_is_linked_at_the_time_of_its_file() {
    let t = table();
    let o = Origin {
        inputs: names(),
        ..Origin::default()
    };
    let bytes = write_table(&t, &recipe(), &o);
    let files: Vec<String> = names().into_iter().map(|n| n.0).collect();
    let mut open = |k: usize| -> Result<(Box<dyn ReadAt>, u64)> {
        let b = index(k);
        let n = b.len() as u64;
        Ok((Box::new(b), n))
    };
    let narrow = parse(br#"{"rt_window":0.05}"#).unwrap();
    let text = link_text(&files, &mut open, &bytes, None, &narrow).unwrap();
    let v = parse(text.as_bytes()).unwrap();
    let id = f64::from(t.id(row_of(&t, ION.0)));
    let mine: Vec<&Value> = v
        .get("links")
        .unwrap()
        .arr()
        .iter()
        .filter(|l| l.get("row").unwrap().f64() == Some(id))
        .collect();
    assert_eq!(mine.len(), FILES, "{text}");
    for (k, l) in mine.iter().enumerate() {
        let num = |key: &str| l.get(key).unwrap().f64().unwrap();
        assert!((num("apex_rt") - at(k, ION.1)).abs() < 1e-3, "{text}");
        assert_eq!(num("n_scans"), 1.0);
        assert!(num("drt").abs() < 1e-3, "from the peak of that file");
    }
}
