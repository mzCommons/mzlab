//! A `.wiff` that holds its own spectra opens alone and gives what the ordinary pair with the same scans gives: files of `tools/wiff_embedded.py`, invented numbers.
//! python3 is required (the test fails without it, it never skips).
#![allow(clippy::disallowed_methods)]
#![cfg(feature = "sciex")]

use std::path::{Path, PathBuf};

use mzlab_core::readers::{self, FileSet, Limits, Member, Reader};

fn files(tag: &str) -> PathBuf {
    let out = std::env::temp_dir().join(format!("mzlab_wiff_inside_{tag}_{}", std::process::id()));
    let tool = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/wiff_embedded.py");
    let st = std::process::Command::new("python3")
        .arg(tool)
        .arg(&out)
        .status()
        .expect("python3 is required");
    assert!(st.success());
    out
}

fn set(dir: &Path, names: &[&str]) -> FileSet {
    let member = |n: &&str| {
        let b = std::fs::read(dir.join(n)).unwrap();
        Member {
            name: n.to_string(),
            dim: b.len() as u64,
            data: Box::new(b),
            sha1: None,
        }
    };
    FileSet {
        members: names.iter().map(member).collect(),
    }
}

/// Every `<spectrum>` of the mzML of each sample.
fn spectra(l: &mut dyn Reader) -> Vec<Vec<String>> {
    (0..l.samples().len())
        .map(|c| {
            let xml = mzlab_core::readers_mzml::write(l, c, Vec::new(), &mut |_, _| {}).unwrap();
            let text = String::from_utf8(xml).unwrap();
            text.split("<spectrum ")
                .skip(1)
                .map(|s| s.split("</spectrum>").next().unwrap().to_string())
                .collect()
        })
        .collect()
}

#[test]
fn a_wiff_with_its_spectra_inside_reads_as_the_pair_with_the_same_scans() {
    let dir = files("same");
    let mut pair =
        readers::open(set(&dir, &["pair.wiff", "pair.wiff.scan"]), &Limits::sito()).unwrap();
    let want = spectra(&mut *pair);
    assert_eq!(
        want.iter().map(Vec::len).collect::<Vec<_>>(),
        [5, 0, 4],
        "the pair itself"
    );
    for name in ["inside.wiff", "long.wiff"] {
        let mut l = readers::open(set(&dir, &[name]), &Limits::sito()).unwrap();
        assert_eq!(spectra(&mut *l), want, "{name}");
        let xml = mzlab_core::readers_mzml::write(&mut *l, 0, Vec::new(), &mut |_, _| {}).unwrap();
        let text = String::from_utf8(xml).unwrap();
        assert_eq!(
            text.matches("<sourceFile ").count(),
            1,
            "{name}: one file, no partner that does not exist"
        );
        let mut quick = readers::open_listing(set(&dir, &[name]), &Limits::sito()).unwrap();
        assert_eq!(
            readers::list_samples(&mut *quick)
                .matches("\"scans\":")
                .count(),
            3,
            "{name}"
        );
    }
}

#[test]
fn an_old_tof_block_is_counted_from_the_pulse_with_the_tick_of_the_converter() {
    let dir = files("tof");
    let mut l = readers::open(set(&dir, &["tof.wiff"]), &Limits::sito()).unwrap();
    let n = l.index(0).unwrap().len();
    let seen: Vec<_> = (0..n)
        .map(|k| l.scan(0, k).unwrap())
        .map(|s| (s.mz, s.intensity))
        .collect();
    // 200 empty bins, a point, 2 empty bins, a point; then 10000 empty bins and two points: m/z = ((bin * 0.625 - 5) * 0.004)^2
    let mz = |bin: f64| ((bin * 0.625 - 5.0) * 0.004).powi(2);
    assert_eq!(
        seen,
        [
            (vec![mz(200.0), mz(203.0)], vec![5.0, 9.0]),
            (vec![mz(10000.0), mz(10001.0)], vec![200.0, 1.0]),
        ]
    );
}

/// A damaged TOF block is left out and told, never left out in silence: the byte after its last token is not zero.
#[test]
fn a_damaged_tof_block_is_counted_as_lost() {
    let dir = files("toflost");
    let path = dir.join("tof.wiff");
    let told = || {
        let mut l = readers::open(set(&dir, &["tof.wiff"]), &Limits::sito()).unwrap();
        let lost = l.losses(0).unwrap();
        assert_eq!(l.index(0).unwrap().len(), lost.read);
        (lost.declared, lost.read)
    };
    assert_eq!(told(), (2, 2));
    let mut bytes = std::fs::read(&path).unwrap();
    let block = [0xfc, 200, 5, 0x82, 9, 0, 0, 0];
    let at = bytes.windows(8).position(|w| w == block).unwrap();
    bytes[at + 7] = 7;
    std::fs::write(&path, bytes).unwrap();
    assert_eq!(told(), (2, 1));
}

#[test]
fn a_wiff_of_a_pair_still_asks_for_its_partner() {
    let dir = files("lone");
    let e = readers::open(set(&dir, &["pair.wiff"]), &Limits::sito())
        .err()
        .unwrap();
    assert_eq!(e.key, "err.file.wiffNoScan");
}
