//! Quadera registration, trace access and partial reads on an invented Jet database.
#![cfg(feature = "misc")]
#[path = "../src/qmp/fixture.rs"]
mod fixture;
use fixture::{database, record};
use mzlab_core::readers::{FileSet, Limits, Member};

#[test]
fn registered_reader_preserves_complete_channels_after_a_cut() {
    let complete = database(&[
        record(1, 1, None, 100, 0.25),
        record(2, 1, Some(18.), 100, 0.25),
    ]);
    for cut in [false, true] {
        let mut data = complete.clone();
        if cut {
            // The missing record could have had the same endpoint.
            data[4096 + 16] = 3;
        }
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
        if cut {
            assert_eq!(trace.id, "Channel 1");
            assert!(trace.q1.is_none());
        } else {
            assert_eq!(trace.q1, Some(18.));
        }
        assert_eq!(trace.intensity, [0.25]);
        assert_eq!(reader.losses(0).unwrap().partial(), cut);
    }
}

#[test]
fn count_distinct_damaged_channels_including_a_partial_one() {
    let data = database(&[
        record(1, 1, None, 100, 0.25),
        record(1, 1, None, 200, f64::NAN),
        record(2, 1, None, 100, f64::NAN),
        record(2, 1, None, 200, f64::NAN),
        record(3, 1, Some(18.), 200, f64::NAN),
    ]);
    let fs = FileSet {
        members: vec![Member {
            name: "invented.QMP".into(),
            dim: data.len() as u64,
            data: Box::new(data),
            sha1: None,
        }],
    };
    let mut reader = mzlab_lettori::open(fs, &Limits::sito()).unwrap();
    let loss = reader.losses(0).unwrap();
    assert_eq!(loss.traces, 2);
    assert_eq!(loss.cause, "warn.file.truncated");
    assert_eq!(reader.chromatograms(0).unwrap().len(), 1);
}
