#![cfg(feature = "thermo")]
//! A `.raw` of the right length whose end was never written gives what the copy cut at the same place gives, with the same notice; zeros that a whole file ends with give none.
use mzlab_core::readers::{FileSet, Limits, Member, Reader};

fn open(b: Vec<u8>) -> mzlab_core::Result<Box<dyn Reader>> {
    let set = FileSet {
        members: vec![Member {
            name: "run.raw".into(),
            dim: b.len() as u64,
            data: Box::new(b),
            sha1: None,
        }],
    };
    mzlab_lettori::open(set, &Limits::sito())
}

/// Number of scans, points of all of them, missing scans, whether a part is told as lost; `None` when the file is refused.
fn seen(b: Vec<u8>) -> Option<(usize, usize, usize, bool)> {
    let mut l = open(b).ok()?;
    let n = l.index(0).unwrap().len();
    let points = (0..n).map(|k| l.scan(0, k).map_or(0, |s| s.mz.len())).sum();
    let told = l.losses(0).unwrap().partial() || l.missing(0) > 0;
    Some((n, points, l.missing(0), told))
}

#[test]
fn a_blank_end_is_a_cut() {
    for f in mzlab_rawsynth::set::files() {
        let len = f.bytes.len();
        for k in 1..40 {
            let at = len * k / 40;
            // the copy stops at a byte that is not zero, so both have the same bytes
            let at = f.bytes[..at].iter().rposition(|&b| b != 0).unwrap() + 1;
            if len - at < 200 {
                continue;
            }
            let mut blank = f.bytes[..at].to_vec();
            blank.resize(len, 0);
            let (blank, cut) = (seen(blank), seen(f.bytes[..at].to_vec()));
            assert_eq!(blank, cut, "{} blank from {at} of {len}", f.name);
        }
    }
}

#[test]
fn a_whole_file_with_zeros_after_it_has_no_notice() {
    for f in mzlab_rawsynth::set::files() {
        let whole = seen(f.bytes.clone()).unwrap();
        for more in [64, 200, 4096, 70_000] {
            let mut b = f.bytes.clone();
            b.resize(b.len() + more, 0);
            assert_eq!(seen(b).unwrap(), whole, "{} and {more} zeros", f.name);
        }
    }
}
