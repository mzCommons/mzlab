//! A diaPASEF run whose isolation window moves at every mobility scan (invented numbers): each scan is an MS2 spectrum, until the caller asks for the
//! neighbours joined. No point is lost and the MS1 stays the same.
#![cfg(feature = "bruker")]

use mzlab_core::mzml::{self, Item, Spectrum};
use mzlab_core::readers::{FileSet, Limits, Member, Reader};

mod common_sqlite;
use common_sqlite::sweep::{self, CYCLES, SCANS};

fn folder(height: u32, step: f64) -> FileSet {
    let (tdf, bin) = sweep::folder(height, step);
    let m = |n: &str, b: Vec<u8>| Member {
        name: format!("x.d/{n}"),
        dim: b.len() as u64,
        data: Box::new(b),
        sha1: None,
    };
    FileSet {
        members: vec![m("analysis.tdf", tdf), m("analysis.tdf_bin", bin)],
    }
}

fn open(height: u32, step: f64) -> Box<dyn Reader> {
    mzlab_lettori::open_sample(folder(height, step), &Limits::desktop(), None).unwrap()
}

fn spectra(l: &mut dyn Reader) -> Vec<Spectrum> {
    let n = l.index(0).unwrap().len();
    (0..n).map(|k| l.scan(0, k).unwrap()).collect()
}

fn counts(s: &[Spectrum], level: u8) -> f64 {
    let own = s.iter().filter(|x| x.level == level);
    own.flat_map(|x| (0..x.mz.len()).map(|i| x.intensity_f64(i)))
        .sum()
}

#[test]
fn a_moving_window_is_joined_only_when_asked_and_no_count_is_lost() {
    let mut l = open(1, 1.0);
    let before = spectra(&mut *l);
    assert_eq!(before.len(), CYCLES * (1 + SCANS as usize));
    let joined = l.join_moving_windows(0).unwrap();
    assert_eq!(joined, Some((before.len(), CYCLES * (1 + 5))));
    let after = spectra(&mut *l);
    assert_eq!(after.len(), CYCLES * 6);
    assert_eq!(l.samples()[0].scansioni, after.len());
    assert_eq!(l.losses(0).unwrap().read, after.len());
    assert_eq!(counts(&before, 2), counts(&after, 2));
    let tic: f64 = l.index(0).unwrap().iter().map(|v| v.tic).sum();
    assert!(tic > 0.0);
    let survey = |s: &[Spectrum]| -> Vec<(String, Vec<f64>, Vec<f32>)> {
        let own = s.iter().filter(|x| x.level == 1);
        own.map(|x| (x.id.clone(), x.mz.clone(), x.intensity.clone()))
            .collect()
    };
    assert_eq!(survey(&before), survey(&after));
    // asked again there is nothing left to join
    assert_eq!(l.join_moving_windows(0).unwrap(), None);

    let mut out = Vec::new();
    mzlab_core::readers_mzml::write(&mut *l, 0, &mut out, &mut |_, _| {}).unwrap();
    let mut read = Vec::new();
    mzml::parse(&out[..], |it| {
        if let Item::Spectrum(s) = it {
            read.push(s);
        }
    })
    .unwrap();
    assert_eq!(read.len(), after.len());
    assert_eq!(read[1].id, "frame=2 window=1-12");
    assert_eq!(read[1].precursor, Some(894.5));
    let text = String::from_utf8(out).unwrap();
    assert!(text.contains("name=\"isolation window lower offset\" value=\"17.5\""));
}

#[test]
fn a_plain_diapasef_run_stays_as_it_is() {
    for (height, step) in [(20, 24.0), (20, 12.0)] {
        let mut l = open(height, step);
        assert_eq!(l.join_moving_windows(0).unwrap(), None);
        assert_eq!(
            l.index(0).unwrap().len(),
            CYCLES * (1 + (SCANS / height) as usize)
        );
    }
}

/// `tests/data/bruker_sweep/moving.d` is this folder, for the test of the centroid step of Flow; `MZLAB_WRITE_FIXTURE=1` writes it again.
#[test]
fn the_folder_on_disk_is_the_one_made_here() {
    let at = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/data/bruker_sweep/moving.d");
    let (tdf, bin) = sweep::folder(1, 1.0);
    for (name, bytes) in [("analysis.tdf", tdf), ("analysis.tdf_bin", bin)] {
        let file = at.join(name);
        if std::env::var_os("MZLAB_WRITE_FIXTURE").is_some() {
            std::fs::create_dir_all(&at).unwrap();
            std::fs::write(&file, &bytes).unwrap();
        }
        assert!(std::fs::read(&file).unwrap() == bytes, "{name}");
    }
}
