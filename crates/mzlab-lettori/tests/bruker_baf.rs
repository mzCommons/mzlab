//! The reader of `analysis.baf` (docs/agenti/bruker-baf.md) on runs made in the test: every coding and scan type, a cut copy, a damaged spectrum, the recalibration, an FT-ICR.
//! Invented numbers only; the mutations are in `robustness_bruker_keys.rs`.
#![cfg(feature = "brukerbaf")]

#[path = "shared/reader_text.rs"]
mod reader_text;
#[path = "shared/via_session.rs"]
mod via_session;

mod common_baf;

use common_baf::*;
use mzlab_core::readers::{FileSet, Limits, Member, Reader};
use reader_text::mzml;

type Members = Vec<(String, Vec<u8>)>;

fn fileset(m: &Members) -> FileSet {
    let member = |(name, b): &(String, Vec<u8>)| Member {
        name: name.clone(),
        dim: b.len() as u64,
        data: Box::new(b.clone()),
        sha1: None,
    };
    FileSet {
        members: m.iter().map(member).collect(),
    }
}

fn folder(baf: Vec<u8>) -> Members {
    vec![("x.d/analysis.baf".to_string(), baf)]
}

fn open(m: &Members) -> Box<dyn Reader> {
    mzlab_lettori::open(fileset(m), &Limits::desktop()).unwrap()
}

/// The mzML element of spectrum `id`.
fn spectrum(t: &str, id: u32) -> &str {
    let from = t.find(&format!("id=\"scan={id}\"")).unwrap();
    &t[from..from + t[from..].find("</spectrum>").unwrap()]
}

#[test]
fn every_coding_and_scan_type_is_read() {
    let mut l = open(&folder(every_kind().bytes()));
    let ix = l.index(0).unwrap().to_vec();
    assert_eq!(ix.len(), 8);
    let of = |k: usize| (ix[k].livello, ix[k].filtro.as_str(), ix[k].precursore);
    assert_eq!(of(0), (1, "TOF MS", None));
    assert_eq!(of(5), (2, "TOF MS2 144.0000@25", Some(144.0)));
    assert_eq!(of(6), (2, "TOF bbCID MS2 @30", Some(250.0)));
    assert_eq!((ix[0].tic, ix[0].base_peak), (168_000.0, Some(160_000.0)));
    assert!((ix[4].rt - 5.0 / 60.0).abs() < 1e-12);
    // the four codings hold the same samples; the profile wins over the lines beside it
    let first = l.scan(0, 0).unwrap();
    // two peaks of five samples and the zeros beside them, out of 2200 samples
    assert_eq!(first.intensity.len(), 14);
    assert_eq!((first.intensity[0], first.intensity[10]), (0.0, 160_000.0));
    assert!(
        (first.mz[0] - 10.497f64.powi(2)).abs() < 1e-12 && (first.mz[10] - 144.0).abs() < 1e-12
    );
    for k in 1..4 {
        let s = l.scan(0, k).unwrap();
        assert_eq!(
            (&s.mz, &s.intensity),
            (&first.mz, &first.intensity),
            "coding {k}"
        );
    }
    let s = l.scan(0, 4).unwrap();
    assert!((s.mz[0] - 10.50025f64.powi(2)).abs() < 1e-12);
    assert_eq!(s.intensity, [900.0, 1200.0]);
    assert!(l.scan(0, 7).unwrap().mz.is_empty());
}

#[test]
fn the_mzml_says_what_the_file_says() {
    let t = mzml(open(&folder(every_kind().bytes())).as_mut());
    for want in [
        "MS:1000815",
        "MS:1000772",
        "MS:1001547\" name=\"Bruker Daltonics maXis series",
        "startTimeStamp=\"2015-03-05T10:30:15+01:00\"",
        "MS:1000073",
    ] {
        assert!(t.contains(want), "{want}");
    }
    assert!(spectrum(&t, 1).contains("MS:1000128") && spectrum(&t, 5).contains("MS:1000127"));
    let ms2 = spectrum(&t, 6);
    for want in [
        "name=\"isolation window target m/z\" value=\"144\"",
        "name=\"isolation window lower offset\" value=\"1.5\"",
        "name=\"charge state\" value=\"2\"",
        "name=\"collision energy\" value=\"25\"",
        "MS:1000133",
        "name=\"scan window upper limit\" value=\"400\"",
    ] {
        assert!(ms2.contains(want), "{want} in {ms2}");
    }
    // every ion of the scan range is fragmented: the range is the window and no ion is selected
    let all = spectrum(&t, 7);
    assert!(
        all.contains("name=\"isolation window lower offset\" value=\"150\"")
            && !all.contains("selected ion m/z"),
        "{all}"
    );
}

#[test]
fn a_q_tof_that_records_no_dissociation_mode_is_cid() {
    let mut run = every_kind();
    run.mode_recorded = false;
    let t = mzml(open(&folder(run.bytes())).as_mut());
    let ms2 = spectrum(&t, 6);
    assert!(
        ms2.contains("MS:1000133") && !ms2.contains("MS:1000044"),
        "{ms2}"
    );
}

#[test]
fn an_ft_icr_is_not_a_time_of_flight() {
    let mut s = Spec::new(POSITIVE_MS1, 1000);
    s.calibration = ft(1.0, 2e8, 2200, 1e6);
    s.profile = Some((samples(&[(1100, 8000)]), Coding::Zlib));
    let mut run = Run::new(vec![s]);
    run.instrument = "solariX XR";
    let mut l = open(&folder(run.bytes()));
    assert_eq!(l.index(0).unwrap()[0].filtro, "FTICR MS");
    assert_eq!(l.scan(0, 0).unwrap().mz[3], 2e8 / 500_001.0);
    let t = mzml(l.as_mut());
    assert!(t.contains("MS:1001548") && t.contains("MS:1000079") && t.contains("MS:1000624"));
}

#[test]
fn the_recalibration_beside_the_data_gives_the_masses() {
    let mut m = folder(every_kind().bytes());
    let mut c = EASY;
    c[3] *= 1.0 + 20e-6;
    m.push(("x.d/Calibrator.ami".into(), ami(&tof10(c, 0.0, None))));
    let mut l = open(&m);
    let mz = l.scan(0, 0).unwrap().mz[10];
    assert!((mz - 144.0 * (1.0 + 20e-6)).abs() < 1e-11, "{mz}");
    let t = mzml(l.as_mut());
    assert!(t.contains("Calibrator.ami"));
    assert!(!l.losses(0).unwrap().partial());
}

/// A recalibration that is there and cannot be used is said, with the masses of the acquisition; one that is not there says nothing.
#[test]
fn a_recalibration_that_cannot_be_used_is_said() {
    let mut c = EASY;
    c[3] *= 1.0 + 20e-6;
    let good = ami(&tof10(c, 0.0, None));
    let read = |ami: Option<Vec<u8>>| {
        let mut m = folder(every_kind().bytes());
        m.extend(ami.map(|b| ("x.d/Calibrator.ami".to_string(), b)));
        let mut l = open(&m);
        (l.scan(0, 0).unwrap().mz[10], l.losses(0).unwrap())
    };
    let (mz, losses) = read(None);
    assert!((mz - 144.0).abs() < 1e-11 && !losses.partial());
    let mut other = c;
    other[1] = 0.5;
    let n = good.len();
    let unusable = [0, 8, n / 10, n / 2, n * 9 / 10, n - 1]
        .map(|k| good[..k].to_vec())
        .into_iter()
        // zeros in the place of the constants, a calibration of another digitizer, bytes after the end
        .chain([
            ami(&vec![0; n - 12]),
            ami(&tof10(other, 0.0, None)),
            [good.clone(), vec![0]].concat(),
        ]);
    for b in unusable {
        let len = b.len();
        let (mz, losses) = read(Some(b));
        assert!((mz - 144.0).abs() < 1e-11, "{len}: {mz}");
        assert_eq!(losses.cause, "warn.bruker.recalibration", "{len}");
        assert!(losses.partial() && losses.lost() == 0, "{len}");
    }
}

/// An FT-ICR does not use the file, whatever it holds.
#[test]
fn the_recalibration_of_an_ft_icr_is_not_missed() {
    let mut s = Spec::new(POSITIVE_MS1, 1000);
    s.calibration = ft(1.0, 2e8, 2200, 1e6);
    s.profile = Some((samples(&[(1100, 8000)]), Coding::Zlib));
    let mut m = folder(Run::new(vec![s]).bytes());
    m.push(("x.d/Calibrator.ami".into(), vec![1, 2, 3]));
    assert!(!open(&m).losses(0).unwrap().partial());
}

#[test]
fn a_copy_cut_short_gives_the_spectra_before_the_cut_and_says_so() {
    let b = every_kind().bytes();
    via_session::loses_the_same(|| open(&folder(b[..b.len() * 3 / 4].to_vec())));
    let mut l = open(&folder(b[..b.len() * 3 / 4].to_vec()));
    let n = l.index(0).unwrap().len();
    assert!((1..8).contains(&n), "{n}");
    let t = mzml(l.as_mut());
    assert!(
        t.contains("&quot;partial&quot;:true"),
        "{}",
        &t[..t.len().min(4000)]
    );
    // without the index and the summary table no number of missing spectra is made up
    let lost = l.losses(0).unwrap();
    assert_eq!((lost.cause, lost.declared), ("warn.file.cutUnknown", n));
}

/// `analysis.baf_idx` of the run: a 12-byte head with the length of the entry, the tag, id and place of each spectrum record, a 12-byte tail.
fn index_of(baf: &[u8]) -> Vec<u8> {
    let word = |at: usize| u32::from_le_bytes(baf[at..at + 4].try_into().unwrap());
    let (mut at, mut idx) = (0, Vec::new());
    while at < baf.len() {
        if word(at + 4) == 0xBFA0_2002 {
            for v in [
                12,
                0xBFA0_5001,
                48,
                0x2002,
                0,
                word(at + 16),
                0,
                at as u32,
                0,
                12,
                0xBFA0_5002,
                0,
            ] {
                idx.extend(u32::to_le_bytes(v));
            }
        }
        at += word(at) as usize;
    }
    idx
}

#[test]
fn a_cut_copy_with_its_index_says_how_many_spectra_are_lost() {
    let b = every_kind().bytes();
    let idx = index_of(&b);
    let whole = open(&folder(b.clone())).index(0).unwrap().len();
    for keep in [b.len() / 4, b.len() / 2] {
        let mut m = folder(b[..keep].to_vec());
        m.push(("x.d/analysis.baf_idx".to_string(), idx.clone()));
        let mut l = open(&m);
        let read = l.index(0).unwrap().len();
        let lost = l.losses(0).unwrap();
        assert_eq!((lost.declared, lost.read), (whole, read), "{keep}");
        assert_eq!(lost.cause, "warn.file.truncated");
    }
}

#[test]
fn a_spectrum_whose_data_are_damaged_is_an_error_not_an_empty_one() {
    let run = every_kind();
    let mut b = run.bytes();
    // the count inside the line block of spectrum 5
    let block = lines(5, run.spectra[4].lines.as_ref().unwrap());
    let at = b.windows(block.len()).position(|w| w == block).unwrap();
    b[at + 52] ^= 1;
    via_session::loses_the_same(|| open(&folder(b.clone())));
    let mut l = open(&folder(b));
    assert!(l.scan(0, 3).is_ok());
    assert_eq!(l.scan(0, 4).unwrap_err().key, "err.file.brukerDamaged");
}

#[test]
fn a_run_of_the_first_programs_opens() {
    let mut s = Spec::new(POSITIVE_MS1, 1000);
    s.calibration = tof3(EASY, (0.0, 0.0), &[], (30.0, 25.0));
    s.calibration.truncate(56);
    s.lines = Some(vec![(2000.0, 1.0)]);
    let mut l = open(&folder(Run::new(vec![s]).bytes()));
    assert!((l.scan(0, 0).unwrap().mz[0] - 144.0).abs() < 1e-11);
    assert!(!l.losses(0).unwrap().partial());
}

#[test]
fn a_calibration_of_an_unknown_kind_is_said() {
    let mut s = Spec::new(POSITIVE_MS1, 1000);
    s.calibration[0] = 99;
    s.lines = Some(vec![(1.0, 1.0)]);
    let e = mzlab_lettori::open(
        fileset(&folder(Run::new(vec![s]).bytes())),
        &Limits::desktop(),
    )
    .err()
    .unwrap();
    assert_eq!(e.key, "err.file.brukerDamaged");
}

#[test]
fn a_data_file_with_another_name_opens_beside_its_index() {
    let b = every_kind().bytes();
    let renamed = vec![
        ("x.d/Sample_A.baf".to_string(), b.clone()),
        ("x.d/analysis.baf_idx".to_string(), index_of(&b)),
        ("x.d/extension.baf".to_string(), vec![0u8; 16]),
    ];
    let mut l = open(&renamed);
    let whole = open(&folder(b.clone())).index(0).unwrap().len();
    assert_eq!(l.index(0).unwrap().len(), whole);
    assert!(!l.losses(0).unwrap().partial());
    // two candidates, or no index: nothing says which file holds the spectra
    let mut two = renamed.clone();
    two.push(("x.d/Sample_B.baf".to_string(), b));
    assert!(mzlab_lettori::open(fileset(&two), &Limits::desktop()).is_err());
    let alone = vec![renamed[0].clone(), renamed[2].clone()];
    assert!(mzlab_lettori::open(fileset(&alone), &Limits::desktop()).is_err());
}

/// The bytes of `every_kind` with the first `upto` bytes overwritten, opened: the losses and the m/z of an MS2 spectrum.
fn overwritten(upto: impl Fn(&[u8]) -> usize) -> (Box<dyn Reader>, usize) {
    let mut b = every_kind().bytes();
    let n = upto(&b);
    b[..n].fill(0xAA);
    (open(&folder(b)), n)
}

#[test]
fn a_run_whose_start_is_overwritten_is_read_and_says_so() {
    let mut whole = open(&folder(every_kind().bytes()));
    let at = |b: &[u8], s: &[u8]| b.windows(s.len()).position(|w| w == s).unwrap();
    // up to the middle of the definitions of the variables, then the whole header
    let inside = |b: &[u8]| at(b, b"Collision_Energy_Act");
    let all = |b: &[u8]| at(b, &0xBFA0_2001u32.to_le_bytes()) - 4;
    for upto in [&inside as &dyn Fn(&[u8]) -> usize, &all] {
        let (mut l, n) = overwritten(upto);
        assert!(n > 200);
        assert_eq!(l.index(0).unwrap().len(), 8);
        for k in [0, 5, 6] {
            assert_eq!(l.scan(0, k).unwrap().mz, whole.scan(0, k).unwrap().mz);
        }
        let losses = l.losses(0).unwrap();
        assert_eq!(losses.cause, "warn.bruker.startDamaged");
    }
    // damaged bytes that read as one entry up to the end of the header do not hide the variables after the damage
    let mut b = every_kind().bytes();
    let (n, end) = (inside(&b), all(&b));
    b[..n].fill(0xAA);
    let fake = n - 40;
    b[fake..fake + 24].fill(0);
    b[fake..fake + 2].copy_from_slice(&((end - fake) as u16).to_le_bytes());
    b[fake + 8] = 20;
    b[fake + 20] = b'x';
    let mut l = open(&folder(b));
    let kept = l.scan_header(0, 5).unwrap().len();
    let (mut alone, _) = overwritten(inside);
    assert_eq!(kept, alone.scan_header(0, 5).unwrap().len());
    assert!(kept >= 2);
}
