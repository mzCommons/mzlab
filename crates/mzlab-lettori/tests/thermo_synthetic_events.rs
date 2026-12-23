#![cfg(feature = "thermo")]
//! The version 66 scan-event layouts of the synthetic `.raw` writer (`mzlab-rawsynth`) read back as written: a counted table with an ion-trap
//! MS3 chain, a tribrid table (survey and dependent events of two sizes) and a described table (events with voltages and names of several
//! lengths). Invented numbers.
#![allow(clippy::indexing_slicing, clippy::unwrap_used)]
use mzlab_core::readers::{FileSet, Limits, Member, ScanEntry};
use mzlab_rawsynth::{Checksum, Event, FtPacket, IndexRow, Instrument, MsTail, RawWriter};

const LOW: f64 = 100.0;
const HIGH: f64 = 1200.0;
const B: f64 = 4.0e12;

fn packet(mz: f32) -> FtPacket {
    FtPacket {
        low: LOW as f32,
        high: HIGH as f32,
        centroids: vec![(mz, 500.0)],
        resolutions: vec![30_000.0],
        noise: vec![[200.0, 50.0, 5.0]],
        ..FtPacket::default()
    }
}

/// A file of one centroid per scan, its events written by `layout`.
fn file(events: &[Event], layout: impl Fn(usize, &Event) -> Vec<u8>) -> Vec<u8> {
    let mut f = RawWriter::memory(66, "synthetic");
    let mut ms = f.ms();
    for (k, e) in events.iter().enumerate() {
        let p = packet(150.0 + k as f32);
        let (tic, base_intensity, base_mz) = p.stats();
        let row = IndexRow {
            rt: 0.01 * k as f64,
            tic,
            base_intensity,
            base_mz,
            low: e.low,
            high: e.high,
            event_number: e.level.into(),
            index_offset: None,
        };
        ms.scan(&p.bytes(), row).unwrap();
    }
    let tail = MsTail {
        schema: &[],
        instrument: Instrument::EXPLORIS,
        times: (0.0, 0.01 * events.len() as f64),
        mass: (LOW, HIGH),
    };
    ms.finish(&tail, |k| layout(k, &events[k]), |_| Vec::new())
        .unwrap();
    f.bytes_with(None, Checksum::Right)
}

fn index(b: Vec<u8>) -> Vec<ScanEntry> {
    let set = FileSet {
        members: vec![Member {
            name: "e.raw".into(),
            dim: b.len() as u64,
            data: Box::new(b),
            sha1: None,
        }],
    };
    let mut l = mzlab_lettori::open(set, &Limits::sito()).unwrap();
    let scans = l.index(0).unwrap().to_vec();
    for k in 0..scans.len() {
        assert_eq!(l.scan(0, k).unwrap().mz, vec![150.0 + k as f64], "scan {k}");
    }
    scans
}

#[test]
fn a_counted_table_keeps_an_ion_trap_ms3_chain() {
    let events = [
        Event::ftms_full(false, LOW, HIGH, B),
        Event::itms_msn(&[500.25], 135.0, 1010.0),
        Event::itms_msn(&[500.25, 320.5], 85.0, 650.0),
    ];
    let scans = index(file(&events, |_, e| e.v66_counted()));
    let levels: Vec<u8> = scans.iter().map(|s| s.livello).collect();
    assert_eq!(levels, [1, 2, 3]);
    assert!(
        scans[1].filtro.starts_with("ITMS + c "),
        "{}",
        scans[1].filtro
    );
    let ends =
        |k: usize, tail: &str| assert!(scans[k].filtro.ends_with(tail), "{}", scans[k].filtro);
    ends(1, " ms2 500.2500@cid35.00 [135.0000-1010.0000]");
    ends(
        2,
        " ms3 500.2500@cid35.00 320.5000@cid35.00 [85.0000-650.0000]",
    );
    assert_eq!(scans[2].precursore, Some(320.5));
}

#[test]
fn a_tribrid_table_reads_survey_and_dependent_events_of_three_sizes() {
    let hcd = |mz: f64| {
        let mut e = Event::ftms_ms2(mz, LOW, mz + 10.0, B);
        e.precursors[0].flag = 11;
        e
    };
    // 56 bytes more for the second step of an MS3
    let mut ms3 = hcd(620.75);
    ms3.level = 3;
    ms3.precursors.push(ms3.precursors[0]);
    ms3.precursors[1].mz = 301.25;
    let events = [Event::ftms_full(false, LOW, HIGH, B), hcd(410.5), ms3];
    let sizes = events.each_ref().map(|e| e.v66_counted().len());
    assert_eq!(sizes, [232, 288, 344]);
    let scans = index(file(&events, |_, e| e.v66_counted()));
    let levels: Vec<u8> = scans.iter().map(|s| s.livello).collect();
    assert_eq!(levels, [1, 2, 3]);
    assert_eq!(scans[1].precursore, Some(410.5));
    let tail = " ms3 620.7500@hcd30.00 301.2500@hcd30.00 [100.0000-630.7500]";
    assert!(scans[2].filtro.ends_with(tail), "{}", scans[2].filtro);
}

#[test]
fn a_described_table_reads_events_of_several_lengths() {
    let mut full = Event::ftms_full(false, LOW, HIGH, B);
    full.voltages = vec![-45.0];
    full.source_fragmentation = true;
    let mut ms2 = Event::ftms_ms2(455.5, LOW, 470.0, B);
    ms2.voltages = vec![-45.0];
    ms2.source_fragmentation = true;
    let mut ms3 = Event::ftms_ms2(455.5, LOW, 470.0, B);
    ms3.level = 3;
    ms3.precursors[0].flag = 11;
    ms3.precursors.push(ms3.precursors[0]);
    ms3.precursors[1].mz = 301.25;
    let events = [full, ms2, ms3];
    let names = ["", "compound one", "c3"];
    let scans = index(file(&events, |k, e| e.v66_described(names[k])));
    let levels: Vec<u8> = scans.iter().map(|s| s.livello).collect();
    assert_eq!(levels, [1, 2, 3]);
    assert!(
        scans[0].filtro.contains(" sid=-45.00 "),
        "{}",
        scans[0].filtro
    );
    assert_eq!(scans[1].precursore, Some(455.5));
    let tail = " ms3 455.5000@hcd30.00 301.2500@hcd30.00 [100.0000-470.0000]";
    assert!(scans[2].filtro.ends_with(tail), "{}", scans[2].filtro);
}
