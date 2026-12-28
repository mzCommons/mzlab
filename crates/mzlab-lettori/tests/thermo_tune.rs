#![cfg(feature = "thermo")]
//! The tune data of a Thermo `.raw` (a schema after the one of the trailer, then one record per tune file) in the fields of `method/1`, through the same
//! opening as the site and the app. Invented numbers.
#![allow(clippy::indexing_slicing, clippy::unwrap_used)]
use mzlab_core::readers::{FileSet, Limits, Member};
use mzlab_rawsynth::{Checksum, Event, FtPacket, IndexRow, Instrument, MsTail, RawWriter};
use serde_json::Value;

const LOW: f64 = 100.0;
const HIGH: f64 = 500.0;
const GAP: u32 = 0;
const BOOL: u32 = 3;
const F32: u32 = 10;

fn schema(fields: &[(u32, &str)]) -> Vec<(u32, String)> {
    fields.iter().map(|(t, l)| (*t, l.to_string())).collect()
}

/// One full scan; `tune`: the voltages of the records of the tune data, two per record.
fn file(tune: &[f32]) -> Vec<u8> {
    let trailer = schema(&[
        (F32, "Ion Injection Time (ms):"),
        (F32, "Elapsed Scan Time (sec):"),
    ]);
    let record: Vec<u8> = [3.0f32, 0.5].iter().flat_map(|v| v.to_le_bytes()).collect();
    file_with(tune, &trailer, &record)
}

fn file_with(tune: &[f32], trailer: &[(u32, String)], record: &[u8]) -> Vec<u8> {
    let p = FtPacket {
        low: LOW as f32,
        high: HIGH as f32,
        centroids: vec![(222.5, 80.0)],
        resolutions: vec![60_000.0],
        noise: vec![[200.0, 50.0, 5.0], [400.0, 60.0, 6.0]],
        ..FtPacket::default()
    };
    let (tic, base_intensity, base_mz) = p.stats();
    let mut f = RawWriter::memory(66, "synthetic");
    let mut ms = f.ms();
    let row = IndexRow {
        rt: 0.01,
        tic,
        base_intensity,
        base_mz,
        low: LOW,
        high: HIGH,
        event_number: 1,
        index_offset: None,
    };
    ms.scan(&p.bytes(), row).unwrap();
    if !tune.is_empty() {
        let records: Vec<u8> = tune.iter().flat_map(|v| v.to_le_bytes()).collect();
        let fields = [
            (GAP, 0, "Tune File Values"),
            (GAP, 0, "POSITIVE POLARITY"),
            (F32, 0, "Tube Lens (V):"),
            (GAP, 0, "NEGATIVE POLARITY"),
            (F32, 0, "Tube Lens (V):"),
        ];
        ms.tune(&fields, records);
    }
    let tail = MsTail {
        schema: trailer,
        instrument: Instrument::EXPLORIS,
        times: (0.0, 0.01),
        mass: (LOW, HIGH),
    };
    let event = Event::ftms_full(true, LOW, HIGH, 4.0e12);
    ms.finish(&tail, |_| event.v66(), |_| record.to_vec())
        .unwrap();
    f.bytes_with(None, Checksum::Right)
}

fn method(b: Vec<u8>) -> Value {
    let set = FileSet {
        members: vec![Member {
            name: "tune.raw".into(),
            dim: b.len() as u64,
            data: Box::new(b),
            sha1: None,
        }],
    };
    let mut r = mzlab_lettori::open(set, &Limits::sito()).unwrap();
    serde_json::from_str(&r.method(0).unwrap()).unwrap()
}

/// `origin key=value unit` of the fields that come from the tune data, after those of the trailer (`of_trailer`: one of its keys).
fn tune_fields(b: Vec<u8>) -> Vec<String> {
    tune_fields_after("Ion Injection Time (ms)", &method(b))
}

fn tune_fields_after(of_trailer: &str, doc: &Value) -> Vec<String> {
    let s = |v: &Value| v.as_str().unwrap_or("-").to_string();
    let fields = doc["fields"].as_array().unwrap();
    assert!(fields.iter().any(|f| f["key"] == of_trailer));
    fields
        .iter()
        .filter(|f| s(&f["origin"]).starts_with("thermo-raw:TuneData"))
        .map(|f| {
            let [o, k, v, u] = ["origin", "key", "value", "unit"].map(|n| s(&f[n]));
            format!("{} {k}={v} {u}", o.trim_start_matches("thermo-raw:"))
        })
        .collect()
}

#[test]
fn the_tune_values_are_fields_named_by_their_titles() {
    let first = [
        "TuneData Tune File Values/NEGATIVE POLARITY/Tube Lens=-37.5 V",
        "TuneData Tune File Values/POSITIVE POLARITY/Tube Lens=41.5 V",
    ];
    assert_eq!(tune_fields(file(&[41.5, -37.5])), first);
    let two = tune_fields(file(&[41.5, -37.5, 60.0, -37.5]));
    assert_eq!(two[..2], first);
    assert_eq!(
        two[3],
        "TuneData#2 Tune File Values/POSITIVE POLARITY/Tube Lens=60 V"
    );
}

#[test]
fn a_file_without_tune_data_or_with_a_cut_record_has_no_tune_fields() {
    assert!(tune_fields(file(&[])).is_empty());
    assert!(tune_fields(file(&[41.5])).is_empty());
}

/// A GC triple quadrupole writes one flag per scan as its whole trailer: it is read, and the tune data after it too.
#[test]
fn a_trailer_of_one_flag_is_read_and_does_not_hide_the_tune_data() {
    let flag = schema(&[(BOOL, "Scan Has Saturated Peaks:")]);
    let doc = method(file_with(&[41.5, -37.5], &flag, &[1]));
    assert_eq!(tune_fields_after("Scan Has Saturated Peaks", &doc).len(), 2);
    assert!(
        !doc["warnings"].to_string().contains("Scan trailer"),
        "{doc}"
    );
}
