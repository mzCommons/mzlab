#![cfg(feature = "thermo")]
//! A trailer record written over with zeros (a hole in a copy) is no record: the scan keeps its points, writes no value of the trailer and is counted as a
//! damaged header. Built files only (invented numbers).
#![allow(clippy::indexing_slicing, clippy::unwrap_used)]
use mzlab_core::readers::{FileSet, Limits, Losses, Member, Reader, HEADER_DAMAGED};
use mzlab_rawsynth::{
    Checksum, Event, FlatPeaks, IndexRow, Instrument, MsTail, RawWriter, NO_METHOD_EVENT,
};

const SCANS: usize = 3;

/// A trailer record of 88 bytes: injection time, charge state and ten values nobody reads.
fn record() -> Vec<u8> {
    let mut b = 12.0f32.to_le_bytes().to_vec();
    b.extend(2u32.to_le_bytes());
    b.extend([7.0f64; 10].map(f64::to_le_bytes).concat());
    b
}

/// A product ion run; `blank` is the scan whose trailer record is zeros.
fn built(blank: Option<usize>) -> Vec<u8> {
    let mut f = RawWriter::memory(63, "synthetic");
    let mut ms = f.ms();
    for k in 0..SCANS {
        let row = IndexRow {
            rt: 0.01 * (k + 1) as f64,
            tic: 300.0,
            base_intensity: 200.0,
            base_mz: 250.0,
            low: 150.0,
            high: 400.0,
            event_number: NO_METHOD_EVENT,
            index_offset: None,
        };
        ms.flat_scan(&FlatPeaks(vec![(200.0, 100.0), (250.0, 200.0)]), row)
            .unwrap();
    }
    let mut schema = vec![
        (10, "Ion Injection Time (ms):".to_string()),
        (8, "Charge State:".to_string()),
    ];
    schema.extend((0..10).map(|i| (11, format!("Filler {i}:"))));
    let tail = MsTail {
        schema: &schema,
        instrument: Instrument::Ms(["TSQ", "TSQ Vantage", "SN00004", "2.3", "1.0"]),
        times: (0.01, 0.01 * SCANS as f64),
        mass: (150.0, 400.0),
    };
    let event = Event {
        level: 2,
        scan_type: 0,
        ..Event::srm(321.0, 20.0, &[(150.0, 400.0)])
    };
    ms.finish(
        &tail,
        |_| event.quadrupole(63),
        |k| {
            if blank == Some(k) {
                vec![0; 88]
            } else {
                record()
            }
        },
    )
    .unwrap();
    f.bytes_with(None, Checksum::Right)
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
fn a_trailer_record_of_zeros_is_a_damaged_header() {
    let (mut sound, mut holed) = (open(built(None)), open(built(Some(1))));
    for k in 0..SCANS {
        let (a, b) = (sound.scan(0, k).unwrap(), holed.scan(0, k).unwrap());
        assert_eq!(a.mz, b.mz, "scan {k}");
        let (a, b) = (sound.scan_extra(0, k, &a), holed.scan_extra(0, k, &b));
        assert_eq!(a.precursors[0].charge, Some(2), "scan {k}");
        assert_eq!(b.precursors[0].charge.is_none(), k == 1, "scan {k}");
        let marked = b.params.iter().any(|(_, v)| v == "trailer");
        assert_eq!(marked, k == 1, "scan {k}");
        let injection = format!("{:?}", b.scan_params).contains("MS:1000927");
        assert_eq!(injection, k != 1, "scan {k}");
    }
    assert_eq!(sound.losses(0).unwrap(), Losses::complete(SCANS));
    let losses = holed.losses(0).unwrap();
    assert_eq!((losses.headers, losses.cause), (1, HEADER_DAMAGED));
}
