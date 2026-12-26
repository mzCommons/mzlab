//! A `.wiff` that holds its own spectra opens alone and gives what the ordinary pair with the same scans gives: files of `tools/wiff_embedded.py`, invented numbers.
//! python3 is required (the test fails without it, it never skips).
#![allow(clippy::disallowed_methods)]
#![cfg(feature = "sciex")]

use std::path::{Path, PathBuf};

use mzlab_core::readers::{self, FileSet, Limits, Member, Reader};
use mzlab_core::wiff::embedded::opens_alone;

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

/// The m/z and counts of every scan of `name`.
fn points(dir: &Path, name: &str) -> Vec<(Vec<f64>, Vec<f32>)> {
    let mut l = readers::open(set(dir, &[name]), &Limits::sito()).unwrap();
    (0..l.index(0).unwrap().len())
        .map(|k| l.scan(0, k).unwrap())
        .map(|s| (s.mz, s.intensity))
        .collect()
}

/// m/z of the synthetic runs at `tick` ticks of 0.625 ns after the pulse.
fn mz(tick: f64) -> f64 {
    ((tick * 0.625 - 5.0) * 0.004).powi(2)
}

#[test]
fn an_old_tof_block_is_counted_from_the_pulse_with_the_tick_of_the_converter() {
    // 200 empty ticks, a point, 2 empty ticks, a point; then 10000 empty ticks and two points: a point is at the end of its tick
    assert_eq!(
        points(&files("tof"), "tof.wiff"),
        [
            (vec![mz(201.0), mz(204.0)], vec![5.0, 9.0]),
            (vec![mz(10001.0), mz(10002.0)], vec![200.0, 1.0]),
        ]
    );
}

/// An experiment with bins two ticks wide: its tokens still count ticks, so the masses are not four times too high.
#[test]
fn an_old_tof_block_with_wide_bins_keeps_its_masses() {
    assert_eq!(
        points(&files("tofwide"), "tof_wide.wiff"),
        [
            (vec![mz(200.0), mz(202.0)], vec![5.0, 9.0]),
            (vec![mz(10000.0), mz(10002.0)], vec![200.0, 1.0]),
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

/// The index of the `.wiff` has the total trace of the run whole: it is what is left when the `.wiff.scan` is lost, and the loss is told.
#[test]
fn a_wiff_without_its_partner_gives_the_total_trace_of_the_pair_and_no_spectrum() {
    let dir = files("lone");
    let tic = |names: &[&str]| {
        let mut l = readers::open(set(&dir, names), &Limits::sito()).unwrap();
        let (n, lost) = (l.index(0).unwrap().len(), l.losses(0).unwrap());
        let ids: Vec<_> = l
            .chromatograms(0)
            .unwrap()
            .into_iter()
            .map(|c| c.id)
            .collect();
        let t = l.chromatogram(0, "TIC").unwrap();
        let xml = mzlab_core::readers_mzml::write(&mut *l, 0, Vec::new(), &mut |_, _| {}).unwrap();
        let sources = String::from_utf8(xml)
            .unwrap()
            .matches("<sourceFile ")
            .count();
        (
            (t.time, t.intensity),
            ids,
            n,
            sources,
            (lost.declared, lost.read, lost.cause),
        )
    };
    let (whole, _, n, files, _) = tic(&["pair.wiff", "pair.wiff.scan"]);
    assert_eq!((n, files), (5, 2));
    let (alone, ids, n, files, lost) = tic(&["pair.wiff"]);
    assert_eq!(alone, whole);
    assert_eq!((ids, n, files), (vec!["TIC".to_string()], 0, 1));
    assert_eq!(lost, (5, 0, readers::MEMBER_MISSING));
}

/// A copy cut short is told as such or opens with the scans it still has: it never asks for a `.wiff.scan` that such a file does not have.
#[test]
fn a_cut_wiff_with_its_spectra_inside_never_asks_for_a_scan_file() {
    let dir = files("cut");
    let whole = std::fs::read(dir.join("inside.wiff")).unwrap();
    let pair = std::fs::read(dir.join("pair.wiff")).unwrap();
    let alone = |b: &[u8]| {
        let member = Member {
            name: "x.wiff".into(),
            dim: b.len() as u64,
            data: Box::new(b.to_vec()),
            sha1: None,
        };
        let members = vec![member];
        readers::open(FileSet { members }, &Limits::sito()).map_err(|e| e.key)
    };
    let (mut refused, mut opened) = (0, 0);
    for cut in (512..whole.len() - 512).step_by(256) {
        let b = &whole[..cut];
        match alone(b) {
            Err(key) => {
                assert!(
                    ["err.file.wiffTruncated", "err.file.wiff"].contains(&key),
                    "cut at {cut}: {key}"
                );
                refused += 1;
            }
            Ok(l) => {
                assert_eq!(l.samples().len(), 3, "cut at {cut}");
                opened += 1;
            }
        }
        assert!(opens_alone(b.to_vec(), "x.wiff"), "cut at {cut}");
    }
    assert!(refused > 0, "no cut was refused ({opened} opened)");
    // one of a pair opens without its spectra, and the page still waits for its partner
    assert!(alone(&pair).is_ok());
    assert!(!opens_alone(pair, "x.wiff"));
    assert!(opens_alone(whole, "x.wiff"));
}
