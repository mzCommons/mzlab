#![cfg(feature = "thermo")]
//! An LCQ run of format version 47, the oldest read (`mzlab_rawsynth::set`, `lcq_v47.raw`): its scan events open with 32 bytes, 40 in version 50 and 80 in version 57.
//! Every scan opens, with the level, polarity, range and precursor of its event. Invented numbers.
#![allow(clippy::indexing_slicing, clippy::unwrap_used)]
use mzlab_core::readers::{FileSet, Limits, Member, Reader};

fn open(name: &str) -> Box<dyn Reader> {
    let mut files = mzlab_rawsynth::set::files().into_iter();
    let bytes = files.find(|f| f.name == name).unwrap().bytes;
    let set = FileSet {
        members: vec![Member {
            name: "run.raw".into(),
            dim: bytes.len() as u64,
            data: Box::new(bytes),
            sha1: None,
        }],
    };
    mzlab_lettori::open(set, &Limits::sito()).unwrap()
}

#[test]
fn a_run_of_version_47_reads_as_one_of_version_62() {
    let (mut first, mut later) = (open("lcq_v47.raw"), open("lcq_v62.raw"));
    for k in 0..6 {
        let (a, b) = (first.scan(0, k).unwrap(), later.scan(0, k).unwrap());
        assert!(!a.mz.is_empty(), "scan {k}");
        assert_eq!((&a.mz, &a.intensity), (&b.mz, &b.intensity), "scan {k}");
        // the short event does not name the analyser ("ITMS")
        let filter = b.filter.replacen("ITMS ", "", 1);
        assert_eq!(
            (&a.filter, a.level, a.polarity),
            (&filter, b.level, b.polarity)
        );
        assert_eq!((a.rt, a.profile), (b.rt, b.profile), "scan {k}");
        assert_eq!(format!("{:?}", a.precursor), format!("{:?}", b.precursor));
    }
}
