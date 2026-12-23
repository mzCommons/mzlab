//! What a copy adds to the files of a run or does to their names: the `._NAME` companions of macOS, a disk that keeps names in upper case.
//! Invented numbers only.
#![cfg(feature = "brukerbaf")]

mod common_baf;

use common_baf::*;
use mzlab_core::readers::{FileSet, Limits, Member};

fn member(name: &str, b: &[u8]) -> Member {
    Member {
        name: name.into(),
        dim: b.len() as u64,
        data: Box::new(b.to_vec()),
        sha1: None,
    }
}

#[test]
fn a_mac_companion_is_never_the_file_of_the_run() {
    let mut s = Spec::new(POSITIVE_MS1, 1000);
    s.profile = Some((samples(&[(1100, 8000)]), Coding::Zlib));
    let baf = Run::new(vec![s]).bytes();
    let alone = |m: Vec<Member>| {
        let mut l = mzlab_lettori::open(FileSet { members: m }, &Limits::desktop()).unwrap();
        assert!(!l.losses(0).unwrap().partial());
        l.scan(0, 0).unwrap().intensity
    };
    let clean = alone(vec![member("x.d/analysis.baf", &baf)]);
    let copied = alone(vec![
        member("x.d/._analysis.baf", b"\0\x05\x16\x07\0\x02\0\0Mac OS X"),
        member("x.d/analysis.baf", &baf),
    ]);
    assert!(!clean.is_empty());
    assert_eq!(clean, copied);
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
