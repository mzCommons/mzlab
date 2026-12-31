#![cfg(feature = "thermo")]
//! A `.raw` whose end is lost after the scan index keeps every scan but not their trailer records: the read is partial, never complete. Built files only
//! (`mzlab_rawsynth::set`, invented numbers).
#![allow(clippy::indexing_slicing, clippy::unwrap_used)]
use mzlab_core::readers::{FileSet, Limits, Member, Reader, TRAILER_LOST};

fn open(bytes: Vec<u8>) -> Box<dyn Reader> {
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
fn a_file_without_its_trailer_records_is_partial() {
    for name in ["exploris_dda_v66.raw", "fusion_v64.raw"] {
        let mut files = mzlab_rawsynth::set::files().into_iter();
        let bytes = files.find(|f| f.name == name).unwrap().bytes;
        let mut whole = open(bytes.clone());
        assert_eq!(whole.losses(0).unwrap().cause, "", "{name}");
        // the trailer records are the last bytes of a built file
        let mut run = open(bytes[..bytes.len() - 8].to_vec());
        let n = run.index(0).unwrap().len();
        assert_eq!(n, whole.index(0).unwrap().len(), "{name}");
        let losses = run.losses(0).unwrap();
        assert_eq!((losses.cause, losses.read), (TRAILER_LOST, n), "{name}");
    }
}
