//! An IDA run of a 4000 QTRAP whose scans have no head and are stored as (m/z, cps) pairs (`tools/wiff_pairs.py`): every scan is read, with the
//! enhanced resolution scans (code 12) in order of m/z, an m/z of two windows as one point with the mean, and apart from the survey; a row with no bytes that says 1 point is an experiment the cycle
//! skipped, not a loss; a block whose intensities do not add up to its ion current is counted as damaged; a component that only describes the
//! instrument leaves the model to the name in the log. Skipped without python3 (`MZLAB_GOLDEN_STRICT=1` fails instead).

#![cfg(feature = "sciex")]

use std::path::{Path, PathBuf};
use std::process::Command;

use mzlab_core::mzml::ChromKind;
use mzlab_core::readers::{self, FileSet, Limits, Member, Reader, DAMAGED};

/// A folder of its own per call: the tests run in parallel threads of one process.
fn generate() -> Option<PathBuf> {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let out = std::env::temp_dir().join(format!("mzlab_wiff_pairs_{}_{n}", std::process::id()));
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/wiff_pairs.py");
    let ok = Command::new("python3")
        .arg(script)
        .arg(&out)
        .output()
        .ok()
        .filter(|o| o.status.success());
    if ok.is_none() {
        assert!(
            std::env::var("MZLAB_GOLDEN_STRICT").is_err(),
            "python3 not available"
        );
        eprintln!("SKIP wiff_pairs: python3 not available");
        return None;
    }
    Some(out)
}

fn open(dir: &Path, name: &str) -> Box<dyn Reader> {
    let member = |ext: &str| {
        let data = std::fs::read(dir.join(format!("{name}.{ext}"))).unwrap();
        Member {
            name: format!("{name}.{ext}"),
            dim: data.len() as u64,
            data: Box::new(data),
            sha1: None,
        }
    };
    let set = FileSet {
        members: vec![member("wiff"), member("wiff.scan")],
    };
    readers::open(set, &Limits::sito()).unwrap()
}

#[test]
fn scans_stored_as_pairs_are_read_and_a_skipped_scan_is_no_loss() {
    let Some(dir) = generate() else { return };
    let mut l = open(&dir, "pairs");
    let n = l.index(0).unwrap().len();
    let scans: Vec<_> = (0..n).map(|k| l.scan(0, k).unwrap()).collect();
    let levels: Vec<u8> = scans.iter().map(|s| s.level).collect();
    assert_eq!(levels, [1, 1, 2, 1, 1]);
    assert_eq!(scans[0].mz, [300.5, 410.25, 520.75]);
    assert_eq!(scans[0].intensity, [100.0, 900.0, 250.0]);
    // the two windows of the enhanced resolution scan overlap: one spectrum in order of m/z
    assert_eq!(scans[1].mz, [408.0, 409.5, 409.75, 410.25, 411.0]);
    // 410.25 was measured in both (80 and 120): one point with the mean
    assert_eq!(scans[1].intensity, [5.0, 10.0, 12.0, 100.0, 30.0]);
    // three values of 410.0 (60, 20, 100): the third is averaged with the mean of the first two
    assert_eq!(scans[4].mz, [410.0, 410.5]);
    assert_eq!(scans[4].intensity, [70.0, 70.0]);
    let losses = l.losses(0).unwrap();
    assert_eq!((losses.lost(), losses.cause), (0, ""));
    // a point for every row, a zero for the skipped scan
    let c = l.chromatograms(0).unwrap();
    assert!(c.iter().all(|c| c.tipo != ChromKind::Srm));
    let tic = l.chromatogram(0, "TIC").unwrap();
    assert_eq!(tic.intensity, [1250.0, 257.0, 100.0, 1220.0, 250.0, 0.0]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_block_that_does_not_add_up_is_damaged_never_a_wrong_spectrum() {
    let Some(dir) = generate() else { return };
    let mut l = open(&dir, "broken");
    assert_eq!(l.index(0).unwrap().len(), 4);
    let losses = l.losses(0).unwrap();
    assert_eq!((losses.lost(), losses.cause), (1, DAMAGED));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_header_names_the_instrument_and_the_scan_type() {
    let Some(dir) = generate() else { return };
    let mut l = open(&dir, "pairs");
    let xml = mzlab_core::readers_mzml::write(&mut *l, 0, Vec::new(), &mut |_, _| {}).unwrap();
    let text = String::from_utf8(xml).unwrap();
    assert!(text.contains("accession=\"MS:1000139\" name=\"4000 QTRAP\""));
    assert_eq!(text.matches("accession=\"MS:1000791\"").count(), 3);
    // the product-ion scan has the ion the survey picked, with the charge the enhanced resolution scan gave it
    assert!(text.contains("name=\"selected ion m/z\" value=\"410.25\""));
    assert_eq!(text.matches("accession=\"MS:1000041\"").count(), 1);
    assert!(text.contains("name=\"charge state\" value=\"2\""));
    // the method leaves Q1 at low resolution for the product-ion scan
    assert!(text.contains("name=\"isolation window lower offset\" value=\"1\""));
    let _ = std::fs::remove_dir_all(dir);
}
