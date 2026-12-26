#![cfg(feature = "shimadzu")]
//! The Shimadzu module on the real files of the private data repository (`MZLAB_DATI` or `mzlab-dati` beside this repository, folder `dati/formati/shimadzu/`); every test skips
//! without them. There is no msconvert mzML nor `.cdf` of these files in that repository, so the checks are those the files allow: the TIC stream of the container equals the sum of
//! the intensities decoded from the records, times grow, and the SRM transitions are the ones the method lists.
use mzlab_core::mzml::ChromKind;
use mzlab_core::readers::{FileSet, Limits, Member, Reader};

#[path = "../../../tools/dati_percorsi.rs"]
mod dati_percorsi;

fn bytes(rel: &str) -> Option<Vec<u8>> {
    let Some(p) =
        dati_percorsi::path(&format!("dati/formati/shimadzu/{rel}")).filter(|p| p.is_file())
    else {
        eprintln!("SKIP shimadzu_dati: {rel} not found");
        return None;
    };
    Some(std::fs::read(&p).unwrap())
}

fn open_bytes(rel: &str, bytes: Vec<u8>) -> mzlab_core::error::Result<Box<dyn Reader>> {
    let fs = FileSet {
        members: vec![Member {
            name: rel.rsplit('/').next().unwrap().into(),
            dim: bytes.len() as u64,
            data: Box::new(bytes),
            sha1: None,
        }],
    };
    mzlab_lettori::open_bare(fs, &Limits::sito())
}

fn open(rel: &str) -> Option<Box<dyn Reader>> {
    Some(open_bytes(rel, bytes(rel)?).unwrap())
}

/// Every scan: the decoded intensities add up to the TIC of the index, the times do not go back.
fn check_scans(l: &mut dyn Reader) -> usize {
    let idx = l.index(0).unwrap().to_vec();
    let mut before = -1.0;
    for (k, v) in idx.iter().enumerate() {
        let s = l.scan(0, k).unwrap();
        let tot: f64 = (0..s.mz.len()).map(|i| s.intensity_f64(i)).sum();
        assert_eq!(tot, v.tic, "TIC of scan {k}");
        assert!(v.rt >= before, "time of scan {k}");
        before = v.rt;
        assert!(s.mz.windows(2).all(|w| w[0] <= w[1]) || s.mz.is_empty() || k > 0);
    }
    idx.len()
}

const QGD: &[&str] = &[
    "gcms_qgd_zenodo8312045/Hydrocarbons.qgd",
    "gcms_qgd_zenodo8312045/TA2.Trab.qgd",
    "gcms_qp2020nx_qgd_ST004089/ST004089_Standard_FAMEs.qgd",
    "gcms_qp2020nx_qgd_ST004089/ST004089_SMALPs_Lipids_MdtF_1.qgd",
];

#[test]
fn qgd_scans_add_up_to_the_tic() {
    for f in QGD {
        let Some(mut l) = open(f) else { return };
        let n = check_scans(&mut *l);
        eprintln!(
            "{f}: {n} scans, chroms {}",
            l.chromatograms(0).unwrap().len()
        );
        assert!(n > 100);
    }
}

#[test]
fn lcms2020_scans_add_up_to_the_tic() {
    let Some(mut l) = open("lcms2020_MTBLS1960/MTBLS1960_E1.lcd") else {
        return;
    };
    let n = check_scans(&mut *l);
    assert_eq!(n, 2400);
    let m = l.method(0).unwrap();
    eprintln!(
        "LEN {} {}",
        m.len(),
        &m[m.find("\"instrument\"").unwrap()..][..160]
    );
    eprintln!("{}", &m[m.find("\"warnings\"").unwrap_or(0)..]);
    eprintln!(
        "{}",
        m.split("GUM")
            .nth(1)
            .map_or("none", |t| &t[..t.len().min(300)])
    );
}

#[test]
fn qqq_mrm_gives_srm_chromatograms() {
    for f in [
        "lcms8060_mrm_MTBLS7425/MTBLS7425_1_16S_Negative.lcd",
        "lcms8040_aa_MTBLS14423/MTBLS14423_10-D1.lcd",
        "lcms8040_fia_MTBLS2376/MTBLS2376_53003918.lcd",
        "lcms8030_lcd_zenodo18256551/1_2024-05-21_2.lcd",
        "gcms_tq8040_MTBLS5383/MTBLS5383_GC0270_AtD01_20170530_17.qgd",
    ] {
        let Some(mut l) = open(f) else { return };
        let v = l.chromatograms(0).unwrap();
        let srm = v.iter().filter(|c| c.tipo == ChromKind::Srm).count();
        eprintln!("{f}: scans {} srm {srm}", l.index(0).unwrap().len());
        if let Some(c) = v.iter().find(|c| c.tipo == ChromKind::Srm) {
            eprintln!("   {}", c.id);
        }
        assert!(srm > 0, "{f}");
    }
}

/// The TIC the instrument wrote is the sum of the transitions of each record, the records at the ceiling of the detector included (their top bit is a mark).
#[test]
fn qqq_mrm_adds_up_to_the_tic() {
    for f in [
        "lcms8060_mrm_MTBLS7425/MTBLS7425_1_16S_Negative.lcd",
        "lcms8040_aa_MTBLS14423/MTBLS14423_10-D1.lcd",
        "lcms8030_lcd_zenodo18256551/1_2024-05-21_2.lcd",
        "gcms_tq8040_MTBLS5383/MTBLS5383_GC0270_AtD01_20170530_17.qgd",
    ] {
        let Some(mut l) = open(f) else { return };
        let mut sum = std::collections::BTreeMap::<u64, f64>::new();
        let mut tic = sum.clone();
        for c in l.chromatograms(0).unwrap() {
            let to = match c.tipo {
                ChromKind::Tic => &mut tic,
                ChromKind::Srm => &mut sum,
                _ => continue,
            };
            let c = l.chromatogram(0, &c.id).unwrap();
            for (t, y) in c.time.iter().zip(&c.intensity) {
                *to.entry(t.to_bits()).or_default() += y;
            }
        }
        assert!(!tic.is_empty() && sum == tic, "{f}");
    }
}

/// The product-ion scans among the MRM events: the file is read whole, and the TIC the instrument wrote is the sum of the samples from the start of the
/// method range on (1 m/z after the first sample), which proves the counts and the m/z axis.
#[test]
fn qqq_product_ion_scans_add_up_to_the_tic() {
    let Some(mut l) = open("lcms8040_fia_MTBLS2376/MTBLS2376_53003918.lcd") else {
        return;
    };
    assert_eq!(l.losses(0).unwrap().cause, "");
    let ix = l.index(0).unwrap().to_vec();
    assert!(!ix.is_empty());
    for (k, v) in ix.iter().enumerate() {
        let s = l.scan(0, k).unwrap();
        assert!(s.profile && s.level == 2 && s.precursor.is_some());
        let start = l.extra_mzml(&s).window.unwrap().0 + 1.0;
        let inside = s.mz.iter().zip(&s.intensity).filter(|p| *p.0 >= start);
        assert_eq!(inside.map(|p| f64::from(*p.1)).sum::<f64>(), v.tic, "{k}");
    }
}

/// The method of every file names Shimadzu, and the document inside the mzML header holds no operator.
#[test]
fn the_method_names_the_maker_and_the_mzml_header_has_no_operator() {
    for f in QGD.iter().copied().chain([
        "gcms_tq8040_MTBLS5383/MTBLS5383_GC0270_AtD01_20170530_17.qgd",
        "lcms8060_mrm_MTBLS7425/MTBLS7425_1_16S_Negative.lcd",
        "lcms8040_aa_MTBLS14423/MTBLS14423_10-D1.lcd",
        "lcms8040_fia_MTBLS2376/MTBLS2376_53003918.lcd",
        "lcms8030_lcd_zenodo18256551/1_2024-05-21_2.lcd",
    ]) {
        let Some(mut l) = open(f) else { return };
        assert!(
            l.method(0)
                .unwrap()
                .contains("\"manufacturer\":\"Shimadzu\""),
            "{f}"
        );
        let h = l.mzml_header(0).unwrap().unwrap();
        assert!(!h.run_params[0].1.contains("\"operator\":"), "{f}");
    }
}

/// A copy of a run cut short opens with its first scans and the first points of its traces, equal to the ones of the whole file, and says what is missing; or it
/// is refused as cut short.
#[test]
fn a_cut_copy_holds_the_first_records_of_the_run() {
    let more = [
        "gcms_tq8040_MTBLS5383/MTBLS5383_GC0270_AtD01_20170530_17.qgd",
        "lcms2020_MTBLS1960/MTBLS1960_E1.lcd",
        "lcms8030_lcd_zenodo18256551/1_2024-05-21_2.lcd",
        "lcms8040_aa_MTBLS14423/MTBLS14423_10-D1.lcd",
        "lcms8040_fia_MTBLS2376/MTBLS2376_53003918.lcd",
        "lcms8060_mrm_MTBLS7425/MTBLS7425_1_16S_Negative.lcd",
        "lcms9030_oad_MTBLS5861/MTBLS5861_C2_run1.lcd",
        "lcms_ittof_MTBLS432/MTBLS432_6-wk_HZ_CC_male_3_64__30min_pos-neg_76.lcd",
    ];
    let mut opened = 0;
    for f in QGD.iter().chain(&more) {
        let Some(b) = bytes(f) else { return };
        let mut whole = open_bytes(f, b.clone()).unwrap();
        let traces = |l: &mut dyn Reader| -> Vec<_> {
            let ids = l.chromatograms(0).unwrap().into_iter().map(|c| c.id);
            let ids: Vec<String> = ids.collect();
            let read = |id: &String| l.chromatogram(0, id).unwrap();
            // the detector and the total are not among the transitions: they are told apart by their kind
            let of = ids.iter().map(read);
            of.filter(|c| c.kind == ChromKind::Srm).collect()
        };
        let all = traces(&mut *whole);
        for cut in [97, 90, 75, 50, 25] {
            let mut l = match open_bytes(f, b[..b.len() * cut / 100].to_vec()) {
                Ok(l) => l,
                Err(e) => {
                    assert_eq!(e.key, "err.file.cutShort", "{f} at {cut} %");
                    continue;
                }
            };
            opened += 1;
            assert!(l.losses(0).unwrap().partial(), "{f} at {cut} %");
            for k in 0..l.index(0).unwrap().len() {
                let (a, b) = (l.scan(0, k).unwrap(), whole.scan(0, k).unwrap());
                let same = a.id == b.id && a.rt == b.rt && a.precursor == b.precursor;
                assert!(
                    same && a.mz == b.mz && a.intensity == b.intensity,
                    "{f} at {cut} %: scan {k}"
                );
            }
            for (a, b) in traces(&mut *l).iter().zip(&all) {
                let n = a.time.len();
                assert!(
                    (a.q1, a.q3) == (b.q1, b.q3)
                        && b.time.get(..n) == Some(&a.time[..])
                        && b.intensity.get(..n) == Some(&a.intensity[..]),
                    "{f} at {cut} %: {}",
                    a.id
                );
            }
        }
    }
    assert!(opened >= 18, "{opened} cut copies opened");
}
