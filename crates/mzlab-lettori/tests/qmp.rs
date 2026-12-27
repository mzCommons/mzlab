//! Quadera registration, trace access and partial reads on an invented Jet database.
#![cfg(feature = "misc")]
#[path = "../src/qmp/fixture.rs"]
mod fixture;
use fixture::{database, record};
use mzlab_core::readers::{FileSet, Limits, Member};

#[test]
fn registered_reader_preserves_complete_channels_after_a_cut() {
    let mut data = database(&[
        record(1, 1, None, 100, 0.25),
        record(2, 1, Some(18.), 100, 0.25),
    ]);
    // Declare one additional record on a page missing from this copy.
    data[4096 + 16] = 3;
    let fs = FileSet {
        members: vec![Member {
            name: "invented.QMP".into(),
            dim: data.len() as u64,
            data: Box::new(data),
            sha1: None,
        }],
    };
    let mut reader = mzlab_lettori::open(fs, &Limits::sito()).unwrap();
    let channels = reader.chromatograms(0).unwrap();
    assert_eq!(channels.len(), 1);
    let trace = reader.chromatogram(0, &channels[0].id).unwrap();
    assert_eq!(trace.q1, Some(18.));
    assert_eq!(trace.intensity, [0.25]);
    assert!(reader.losses(0).unwrap().partial());
}
