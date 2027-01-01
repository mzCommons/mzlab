#![cfg(feature = "thermo")]
//! A scan found damaged only while it is decoded for the conversion is in the record of the mzML written (`write_whole`). Built files only
//! (`mzlab_rawsynth::set`, invented numbers).
#![allow(clippy::indexing_slicing, clippy::unwrap_used)]
use mzlab_core::readers::{FileSet, Limits, Member, Reader};
use mzlab_core::readers_mzml::Conversion;

const NAME: &str = "exploris_dda_v66.raw";

/// A built run with the packet of its last scan written over with zeros when `hole`, and the number of its scans.
fn run(hole: bool) -> (Box<dyn Reader>, usize) {
    let mut files = mzlab_rawsynth::set::files().into_iter();
    let mut bytes = files.find(|f| f.name == NAME).unwrap().bytes;
    let raw = opentfraw::RawFileReader::open(std::io::Cursor::new(bytes.clone())).unwrap();
    let n = raw.scan_index.len();
    if hole {
        let last = &raw.scan_index[n - 1];
        let at = (raw.data_addr + last.offset) as usize;
        bytes[at..at + last.data_size as usize].fill(0);
    }
    let set = FileSet {
        members: vec![Member {
            name: "run.raw".into(),
            dim: bytes.len() as u64,
            data: Box::new(bytes),
            sha1: None,
        }],
    };
    (mzlab_lettori::open(set, &Limits::sito()).unwrap(), n)
}

/// The mzML as `write_whole` gives it, and how many times the output was opened.
fn converted(hole: bool) -> (String, usize, usize) {
    let (mut l, n) = run(hole);
    let mut opened = 0;
    let mut open = |_| {
        opened += 1;
        Ok(Vec::new())
    };
    let (out, _) = Conversion::default()
        .write_whole(&mut *l, 0, &mut open, &mut |_, _| {})
        .unwrap();
    (String::from_utf8(out).unwrap(), n, opened)
}

#[test]
fn a_scan_damaged_when_decoded_is_in_the_record() {
    let (mzml, n, opened) = converted(true);
    let want = format!("\"declared\":{n},\"read\":{},\"partial\":true", n - 1);
    let quoted = want.replace('"', "&quot;");
    assert!(
        mzml.contains(&want) || mzml.contains(&quoted),
        "record of the damaged run: {}",
        &mzml[..4000.min(mzml.len())]
    );
    assert_eq!(opened, 2);
}

#[test]
fn a_sound_run_is_written_once_with_the_same_bytes() {
    let (mzml, _, opened) = converted(false);
    assert_eq!(opened, 1);
    let (mut l, _) = run(false);
    let plain = Conversion::default()
        .write(&mut *l, 0, Vec::new(), &mut |_, _| {})
        .unwrap();
    assert_eq!(mzml.as_bytes(), plain);
}
