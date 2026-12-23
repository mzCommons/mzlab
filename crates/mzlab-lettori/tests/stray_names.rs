//! What a copy adds to the files of a run or does to their names: the `._NAME` companions of macOS, a disk that keeps names in upper case.
//! Invented numbers only.
#![cfg(all(
    feature = "agilent",
    feature = "brukerbaf",
    feature = "brukerflex",
    feature = "waters"
))]

#[path = "../../mzlab-core/tests/agilent_synth/mod.rs"]
mod agilent_synth;
mod common_baf;
mod common_flex;
mod common_waters;

use mzlab_core::readers::{FileSet, Limits, Member};

type Files = Vec<(String, Vec<u8>)>;

fn mzml(files: Files) -> String {
    let member = |(name, b): (String, Vec<u8>)| Member {
        name,
        dim: b.len() as u64,
        data: Box::new(b),
        sha1: None,
    };
    let members = files.into_iter().map(member).collect();
    let mut l = mzlab_lettori::open(FileSet { members }, &Limits::desktop()).unwrap();
    assert!(!l.losses(0).unwrap().partial());
    let mut o = Vec::new();
    mzlab_core::readers_mzml::write(l.as_mut(), 0, &mut o, &mut |_, _| {}).unwrap();
    String::from_utf8(o).unwrap()
}

/// The spectra and chromatograms of an mzML, without the lists of the files given: the CLI and the page leave the companions out of them before.
fn data(t: &str) -> &str {
    &t[t.find("<spectrumList ").unwrap()..t.find("</run>").unwrap()]
}

/// The run with a companion before every file, as a listing in name order gives them.
fn copied(files: &Files) -> Files {
    let mut all = Vec::new();
    for (n, b) in files {
        let (dir, file) = n.rsplit_once('/').unwrap();
        let companion = b"\0\x05\x16\x07\0\x02\0\0Mac OS X        ".repeat(40);
        all.push((format!("{dir}/._{file}"), companion));
        all.push((n.clone(), b.clone()));
    }
    all
}

fn baf() -> Files {
    use common_baf::*;
    let mut s = Spec::new(POSITIVE_MS1, 1000);
    s.profile = Some((samples(&[(1100, 8000)]), Coding::Zlib));
    vec![("x.d/analysis.baf".into(), Run::new(vec![s]).bytes())]
}

fn agilent() -> Files {
    let (scan, peak) = agilent_synth::encode(&agilent_synth::sample());
    vec![
        ("x.D/AcqData/MSScan.bin".into(), scan),
        ("x.D/AcqData/MSPeak.bin".into(), peak),
    ]
}

fn waters() -> Files {
    let named = |(n, b)| (format!("X.raw/{n}"), b);
    common_waters::folder_file()
        .into_iter()
        .map(named)
        .collect()
}

#[test]
fn a_mac_companion_is_never_a_file_of_the_run() {
    let flex = common_flex::sample("mix", &common_flex::plate());
    for (maker, files) in [
        ("agilent", agilent()),
        ("waters", waters()),
        ("baf", baf()),
        ("flex", flex),
    ] {
        let with = mzml(copied(&files));
        let clean = mzml(files);
        assert!(clean.contains("<spectrum "), "{maker}");
        assert!(data(&clean) == data(&with), "{maker}");
    }
}

#[test]
fn a_timstof_database_is_not_its_companion() {
    let names = ["x.d/._analysis.tdf", "x.d/analysis.tdf"];
    let member = |n: &&str| Member {
        name: n.to_string(),
        dim: 0,
        data: Box::new(Vec::new()),
        sha1: None,
    };
    let fs = FileSet {
        members: names.iter().map(member).collect(),
    };
    assert_eq!(fs.find("analysis.tdf"), Some(1));
}

#[test]
fn a_flex_sample_in_upper_case_is_a_run() {
    use mzlab_lettori::folder::{has_spots, is_run};
    let root = std::env::temp_dir().join(format!("mzlab-stray-{}", std::process::id()));
    let spectrum = root.join("PLATE/0_B1/1/1SREF");
    std::fs::create_dir_all(&spectrum).unwrap();
    std::fs::write(spectrum.join("FID"), [0; 8]).unwrap();
    std::fs::write(spectrum.join("ACQUS"), "##ORIGIN= Bruker Flex\n").unwrap();
    assert!(is_run(&root.join("PLATE")) && has_spots(&root.join("PLATE")));
    assert!(is_run(&spectrum));
    std::fs::remove_dir_all(&root).unwrap();
}
