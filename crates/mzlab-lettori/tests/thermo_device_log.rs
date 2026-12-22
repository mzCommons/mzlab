#![cfg(feature = "thermo")]
//! The status log of the pump and of the oven of a Thermo `.raw` (synthetic file, invented numbers): its values are series of `method/1.log_series` and
//! come back point by point; the audit trail, which counts its records in place of the time, is no series; a log that cannot be read is said.
#![allow(clippy::indexing_slicing, clippy::unwrap_used)]

use std::io::Cursor;

use mzlab_core::readers::{FileSet, Limits, Member};
use mzlab_rawsynth::{Checksum, RawWriter};
use opentfraw::RawFileReader;

mod common_thermo_multi_uv;

const LABELS: [&str; 4] = [
    "Pump.Left.Flow",
    "Pump.Left.Pressure {bar}",
    "Oven.Temperature (°C)",
    "Ready",
];

fn records() -> Vec<(f32, Vec<f32>)> {
    (0..5)
        .map(|k| {
            let k = k as f32;
            (
                0.25 * k + 0.1,
                vec![0.3 + 0.1 * k, 200.0 - k, 40.0 + 0.5 * k, 1.0],
            )
        })
        .collect()
}

fn file(labels: &[&str], records: &[(f32, Vec<f32>)]) -> Vec<u8> {
    let mut f = RawWriter::memory(66, "synthetic");
    common_thermo_multi_uv::ms_run(&mut f, 4);
    f.device_log(labels, records).unwrap();
    let audit: Vec<_> = (0..3)
        .map(|k| (k as f32, vec![2.0 * k as f32, 1.0]))
        .collect();
    f.device_log(&["Category", "Level"], &audit).unwrap();
    f.bytes_with(None, Checksum::Right)
}

fn open(b: &[u8]) -> Box<dyn mzlab_core::readers::Reader> {
    let set = FileSet {
        members: vec![Member {
            name: "pump.raw".into(),
            dim: b.len() as u64,
            data: Box::new(b.to_vec()),
            sha1: None,
        }],
    };
    mzlab_lettori::open(set, &Limits::desktop()).unwrap()
}

#[test]
fn the_values_of_the_pump_and_of_the_oven_are_series_over_time() {
    let b = file(&LABELS, &records());
    let mut l = open(&b);
    let doc = l.method(0).unwrap();
    for id in [
        "device:1/Pump.Left.Flow",
        "device:1/Pump.Left.Pressure",
        "device:1/Oven.Temperature",
    ] {
        assert!(doc.contains(&format!("\"id\":\"{id}\"")), "{id}: {doc}");
    }
    assert!(doc.contains("\"group\":\"Pump.Left\",\"name\":\"Pressure\",\"unit\":\"bar\""));
    assert!(!doc.contains("/Ready\""), "a value that never changes");
    let ready = r#"{"origin":"thermo-raw:DeviceLog/1","key":"Ready","value":"1"}"#;
    assert!(doc.contains(ready), "but a field of the file: {doc}");
    assert!(!doc.contains("Category"), "the audit trail has no time");
    assert!(!doc.contains("Device log"), "every log is read");

    let c = l.chromatogram(0, "device:1/Oven.Temperature").unwrap();
    assert_eq!(c.unit, "°C");
    let near = |a: &[f64], b: &[f64]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6);
    assert!(near(&c.time, &[0.1, 0.35, 0.6, 0.85, 1.1]), "{:?}", c.time);
    assert!(near(&c.intensity, &[40.0, 40.5, 41.0, 41.5, 42.0]));
}

#[test]
fn a_log_that_cannot_be_read_is_said() {
    let mut b = file(&LABELS, &records());
    let at = b.windows(4).rposition(|w| w == [0xA, 0, 0, 0]).unwrap();
    // the schema of the pump: the count of its fields is wrong
    let first = b[..at]
        .windows(12)
        .position(|w| w == [4, 0, 0, 0, 0xA, 0, 0, 0, 0, 0, 0, 0])
        .unwrap();
    b[first] = 200;
    let r = RawFileReader::open(Cursor::new(&b)).unwrap();
    let (logs, unread) = r.device_logs(&mut Cursor::new(&b));
    assert_eq!((logs.len(), unread), (0, 1));
    assert!(open(&b).method(0).unwrap().contains("Device log"));
}
