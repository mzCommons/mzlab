#![cfg(feature = "thermo")]
//! A scan record written over with zeros (a hole in a copy) decodes as an empty packet: it is counted as damaged, not taken for a scan without ions. A scan
//! the index gives no ions for stays sound. Built files only (`mzlab_rawsynth::set`, invented numbers).
#![allow(clippy::indexing_slicing, clippy::unwrap_used)]
use mzlab_core::readers::{FileSet, Limits, Losses, Member, Reader, RAW_DAMAGED};

/// The bytes of a built file and where the packet of each of its scans starts.
fn built(name: &str) -> (Vec<u8>, Vec<usize>) {
    let mut files = mzlab_rawsynth::set::files().into_iter();
    let bytes = files.find(|f| f.name == name).unwrap().bytes;
    let raw = opentfraw::RawFileReader::open(std::io::Cursor::new(bytes.clone())).unwrap();
    let at = raw
        .scan_index
        .iter()
        .map(|e| (raw.data_addr + e.offset) as usize)
        .collect();
    (bytes, at)
}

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
fn a_packet_of_zeros_is_a_damaged_scan() {
    for name in ["exploris_dda_v66.raw", "fusion_v64.raw"] {
        let (mut bytes, at) = built(name);
        let n = at.len();
        let mut sound = open(bytes.clone());
        for k in 0..n {
            assert!(!sound.scan(0, k).unwrap().mz.is_empty(), "{name} scan {k}");
        }
        assert_eq!(sound.losses(0).unwrap(), Losses::complete(n), "{name}");
        bytes[at[1]..at[2]].fill(0);
        let mut run = open(bytes);
        for k in 0..n {
            assert_eq!(run.scan(0, k).unwrap().mz.is_empty(), k == 1, "{name} {k}");
        }
        let want = Losses::of(n, n - 1, RAW_DAMAGED);
        assert_eq!(run.losses(0).unwrap(), want, "{name}");
    }
}
