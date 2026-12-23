//! Synthetic Thermo `.raw` files (version 66, invented numbers) with an MS run and analog controllers: multi-UV (`UV_VIS_1`, `UV_VIS_2`), multi-pressure
//! (`Pump_A`, `Pump_B`), 0-MS files (`#4932`) and two MS runs (`#5241`). The layout is the one of `mzlab-rawsynth`; this module only says what goes in.
#![allow(dead_code, clippy::indexing_slicing, clippy::unwrap_used)]

use mzlab_rawsynth::{Analog, Checksum, Event, FtPacket, IndexRow, Instrument, MsTail, RawWriter};
use std::io::Cursor;

const B_COEF: f64 = 4.0e12;
const LOW: f64 = 100.0;
const HIGH: f64 = 1500.0;

pub struct AnalogSpec<'a> {
    pub name: &'a str,
    pub unit: &'a str,
    pub stride_16: bool,
    pub points: &'a [(f64, f64)], // (time_min, value)
}

fn new_file() -> RawWriter<Cursor<Vec<u8>>> {
    RawWriter::memory(66, "synthetic")
}

/// An MS run of `scans` centroid full scans (two peaks each).
pub fn ms_run(f: &mut RawWriter<Cursor<Vec<u8>>>, scans: u32) {
    let mut ms = f.ms();
    for k in 0..scans {
        let p = FtPacket {
            low: LOW as f32,
            high: HIGH as f32,
            centroids: vec![
                (250.25 + k as f32, 1000.0 + 100.0 * k as f32),
                (400.5, 800.0),
            ],
            resolutions: vec![120_000.0; 2],
            noise: (0..4)
                .map(|k| [200.0 + 100.0 * k as f32, 50.0, 5.0])
                .collect(),
            ..FtPacket::default()
        };
        let (tic, base_intensity, base_mz) = p.stats();
        let row = IndexRow {
            rt: 0.1 * f64::from(k + 1),
            tic,
            base_intensity,
            base_mz,
            low: LOW,
            high: HIGH,
            event_number: mzlab_rawsynth::NO_METHOD_EVENT,
            index_offset: None,
        };
        ms.scan(&p.bytes(), row).unwrap();
    }
    let tail = MsTail {
        schema: &[],
        instrument: Instrument::EXPLORIS,
        times: (0.0, 0.1 * f64::from(scans)),
        mass: (LOW, HIGH),
    };
    ms.finish(
        &tail,
        |_| Event::ftms_full(false, LOW, HIGH, B_COEF).v66(),
        |_| Vec::new(),
    )
    .unwrap();
}

fn analogs(f: &mut RawWriter<Cursor<Vec<u8>>>, specs: &[AnalogSpec<'_>]) {
    for s in specs {
        let label = if s.unit.is_empty() {
            s.name.to_string()
        } else {
            format!("{} {}", s.name, s.unit)
        };
        let instrument = Instrument::analog(s.name, "Dionex", "VWD", "SN-UV1", &label);
        f.analog(&Analog {
            points: s.points,
            with_times: s.stride_16,
            instrument,
            mass: (LOW, HIGH),
        })
        .unwrap();
    }
}

pub fn build_raw(ms_scans: u32, analogs_: &[AnalogSpec<'_>], corrupt_first_ctrl: bool) -> Vec<u8> {
    let mut f = new_file();
    if ms_scans > 0 {
        ms_run(&mut f, ms_scans);
    }
    analogs(&mut f, analogs_);
    let mut listed = f.controllers();
    if corrupt_first_ctrl {
        // a 16-byte block at the end: its run header is cut (`Warning::Skipped`)
        listed.insert(0, f.bytes(&[0u8; 16]).unwrap());
    }
    f.bytes_with(Some(&listed), Checksum::Right)
}

/// An MS run whose controller comes after the analog ones, as in the instrument files where the MS run header sits near the end:
/// the file bytes and the address of the MS run header (a cut there leaves every analog header readable).
pub fn build_raw_ms_last(ms_scans: u32, analogs: &[AnalogSpec<'_>]) -> (Vec<u8>, u64) {
    let (out, addrs) = build_raw_ms_last_addrs(ms_scans, analogs);
    (out, addrs.last().copied().unwrap_or(0))
}

/// `build_raw_ms_last` with the address of every controller's run header, in file order (the MS one last).
pub fn build_raw_ms_last_addrs(ms_scans: u32, analogs: &[AnalogSpec<'_>]) -> (Vec<u8>, Vec<u64>) {
    build_raw_ms_last_listed(ms_scans, analogs, false)
}

/// `build_raw_ms_last_addrs`, with the file info listing the MS run header first when `ms_listed_first` (the file bytes keep it last).
pub fn build_raw_ms_last_listed(
    ms_scans: u32,
    analogs_: &[AnalogSpec<'_>],
    ms_listed_first: bool,
) -> (Vec<u8>, Vec<u64>) {
    let mut f = new_file();
    analogs(&mut f, analogs_);
    ms_run(&mut f, ms_scans);
    let addrs = f.controllers();
    let mut listed = addrs.clone();
    if ms_listed_first {
        listed.rotate_right(1);
    }
    (f.bytes_with(Some(&listed), Checksum::Right), addrs)
}

/// A file with two MS controllers (`first_scans` and `second_scans` scans): the reader opens the first and must say that the second is left out (`#5241`).
pub fn build_raw_two_ms(first_scans: u32, second_scans: u32) -> Vec<u8> {
    let mut f = new_file();
    ms_run(&mut f, first_scans);
    ms_run(&mut f, second_scans);
    f.bytes_with(None, Checksum::Right)
}
