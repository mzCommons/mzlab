#![cfg(feature = "thermo")]
//! The times and the unit of a Thermo channel that holds one value per sample (pump and autosampler pressure), and a file whose MS run has no scan
//! (`#7523`). Invented numbers only.
#![allow(clippy::indexing_slicing, clippy::unwrap_used)]

use std::io::Cursor;

use mzlab_core::readers::{FileSet, Limits, Member, Reader};
use mzlab_rawsynth::{Analog, Checksum, Instrument, RawWriter};
use opentfraw::{RawFileReader, Warning};

mod common_thermo_multi_uv;
use common_thermo_multi_uv::{
    build_raw, build_raw_ms_last_addrs, build_raw_ms_last_listed, ms_run, AnalogSpec,
};

/// An autosampler writes a value when the pressure changes: the times are uneven.
const UNEVEN: [(f64, f64); 5] = [
    (0.0, 300.0),
    (0.02, 310.0),
    (0.05, 305.0),
    (2.0, 120.0),
    (6.0, 90.0),
];

fn spec(name: &'static str, unit: &'static str) -> AnalogSpec<'static> {
    AnalogSpec {
        name,
        unit,
        stride_16: false,
        points: &UNEVEN,
    }
}

fn times() -> Vec<f64> {
    UNEVEN.iter().map(|p| p.0).collect()
}

fn reader(raw: &[u8]) -> mzlab_core::Result<Box<dyn Reader>> {
    let set = FileSet {
        members: vec![Member {
            name: "run.raw".into(),
            dim: raw.len() as u64,
            data: Box::new(raw.to_vec()),
            sha1: None,
        }],
    };
    mzlab_lettori::open(set, &Limits::sito())
}

/// Where `value` stands in the run header at `rh` (the times come before its addresses).
fn time_at(raw: &[u8], rh: usize, value: f64) -> usize {
    let w = value.to_le_bytes();
    rh + raw[rh..rh + 200].windows(8).position(|b| b == w).unwrap()
}

#[test]
fn uneven_times_come_from_the_index() {
    let raw = build_raw(3, &[spec("Sampler_Pressure", "bar")], false);
    let c = reader(&raw)
        .unwrap()
        .chromatogram(0, "Sampler_Pressure")
        .unwrap();
    assert_eq!(c.time, times());
}

#[test]
fn a_run_header_without_times_does_not_put_every_point_at_zero() {
    let (mut raw, addrs) = build_raw_ms_last_addrs(3, &[spec("Pump_A", "bar")]);
    let at = time_at(&raw, addrs[0] as usize, 6.0);
    raw[at..at + 8].fill(0);
    let c = reader(&raw).unwrap().chromatogram(0, "Pump_A").unwrap();
    assert_eq!(c.time, times());
}

/// A pump with 16 bytes a sample whose second number is zero, not the time.
#[test]
fn sixteen_bytes_without_a_time_take_the_time_of_the_index() {
    let mut s = spec("Pump_A", "bar");
    s.stride_16 = true;
    let mut raw = build_raw(3, &[s], false);
    for (t, y) in UNEVEN {
        let pair = [y.to_le_bytes(), t.to_le_bytes()].concat();
        let at = raw.windows(16).position(|b| b == pair).unwrap();
        raw[at + 8..at + 16].fill(0);
    }
    let c = reader(&raw).unwrap().chromatogram(0, "Pump_A").unwrap();
    assert_eq!(c.time, times());
}

#[test]
fn a_damaged_index_leaves_the_even_times_of_the_run_header() {
    let mut raw = build_raw(3, &[spec("Pump_A", "bar")], false);
    // the time of the third sample, in its index row only
    let w = 0.05f64.to_le_bytes();
    let at = raw.windows(8).position(|b| b == w).unwrap();
    raw[at..at + 8].copy_from_slice(&f64::NAN.to_le_bytes());
    let c = reader(&raw).unwrap().chromatogram(0, "Pump_A").unwrap();
    assert_eq!(c.time, [0.0, 1.5, 3.0, 4.5, 6.0]);
}

#[test]
fn a_unit_in_brackets_makes_a_pressure() {
    // a pump that leaves the channel label empty and names the value axis
    let mut f = RawWriter::memory(66, "synthetic");
    ms_run(&mut f, 3);
    let axis = [
        "Pump (Pump 1)",
        "Pump",
        "1",
        "2",
        "3",
        "",
        "",
        "Pressure (bar)",
        "",
    ];
    f.analog(&Analog {
        points: &UNEVEN,
        with_times: false,
        instrument: Instrument::Analog(axis),
        mass: (100.0, 200.0),
    })
    .unwrap();
    let raw = f.bytes_with(None, Checksum::Right);
    let c = reader(&raw)
        .unwrap()
        .chromatogram(0, "Pump (Pump 1)")
        .unwrap();
    assert_eq!(c.unit, "pascal");
    assert!((c.intensity[0] - 3.0e7).abs() < 1.0);
    // the label with the unit in brackets
    let raw = build_raw(3, &[spec("Pump 1", "Pressure (bar)")], false);
    let c = reader(&raw).unwrap().chromatogram(0, "Pump 1").unwrap();
    assert_eq!(c.unit, "pascal");
    // brackets in the name itself are not a unit
    let raw = build_raw(3, &[spec("Fan (left)", "")], false);
    let c = reader(&raw).unwrap().chromatogram(0, "Fan (left)").unwrap();
    assert_eq!((c.unit.as_str(), c.intensity[0]), ("", 300.0));
}

/// Chromeleon writes the unit alone in the channel label.
#[test]
fn a_label_that_is_only_a_unit_gives_the_unit() {
    let unit = |name: &'static str, label: &'static str| {
        let mut f = RawWriter::memory(66, "synthetic");
        ms_run(&mut f, 3);
        f.analog(&Analog {
            points: &UNEVEN,
            with_times: true,
            instrument: Instrument::analog(name, "Link", "Master Device", "", label),
            mass: (100.0, 200.0),
        })
        .unwrap();
        let raw = f.bytes_with(None, Checksum::Right);
        reader(&raw).unwrap().chromatogram(0, name).unwrap().unit
    };
    assert_eq!(unit("Emission_1", "counts"), "counts");
    assert_eq!(unit("Oven_Temp", "°C"), "°C");
    assert_eq!(unit("Pump_Pressure", "bar"), "pascal");
    // the name, or a sentence, is no unit
    assert_eq!(unit("Fan", "Fan"), "");
    assert_eq!(unit("Fan", "left side"), "");
}

/// The inputs for an external detector: two values per sample, both in volts.
#[test]
fn both_analog_inputs_of_the_mass_spectrometer_are_traces_in_volts() {
    let points: Vec<(f64, Vec<f64>)> = (0..4)
        .map(f64::from)
        .map(|k| (0.01 + 0.2 * k * k, vec![0.0012 * k, 5.0 - k]))
        .collect();
    let mut f = RawWriter::memory(66, "synthetic");
    ms_run(&mut f, 3);
    f.analog_inputs(&points).unwrap();
    let raw = f.bytes_with(None, Checksum::Right);
    let mut r = reader(&raw).unwrap();
    for (i, id) in ["Analog Input 1", "Analog Input 2"].iter().enumerate() {
        let c = r.chromatogram(0, id).unwrap();
        assert_eq!(c.unit, "V");
        assert_eq!(c.time, points.iter().map(|p| p.0).collect::<Vec<_>>());
        assert_eq!(
            c.intensity,
            points.iter().map(|p| p.1[i]).collect::<Vec<_>>()
        );
    }
}

/// A pump writes the same two values per sample and titles its axis: a pressure in that unit, not volts; the channel it never wrote is not a trace.
#[test]
fn a_pump_with_the_layout_of_the_inputs_is_a_pressure() {
    let ids = |second: f64, axis: &'static str| {
        let points: Vec<(f64, Vec<f64>)> = (0..4)
            .map(f64::from)
            .map(|k| (0.1 * k, vec![150.0 + k, second * k]))
            .collect();
        let mut f = RawWriter::memory(66, "synthetic");
        ms_run(&mut f, 3);
        f.pump_inputs(&points, axis).unwrap();
        let raw = f.bytes_with(None, Checksum::Right);
        let mut r = reader(&raw).unwrap();
        r.chromatograms(0)
            .unwrap()
            .iter()
            .filter(|c| {
                c.id.contains("Pressure") || c.id.contains("Input") || c.id.contains("Flow")
            })
            .map(|c| c.id.clone())
            .map(|id| {
                let c = r.chromatogram(0, &id).unwrap();
                (id, c.unit, c.intensity[3])
            })
            .collect::<Vec<_>>()
    };
    let row = |id: &str, unit: &str, y: f64| (id.to_string(), unit.to_string(), y);
    assert_eq!(
        ids(0.0, "Pressure (bar)"),
        [row("Pump Pressure 1", "pascal", 153.0 * 1e5)]
    );
    assert_eq!(ids(1.0, "Pressure (bar)").len(), 2);
    assert_eq!(ids(0.0, "Flow (mL/min)"), [row("Flow 1", "mL/min", 153.0)]);
    // no unit in brackets: the volts of the converter, both inputs
    assert_eq!(ids(0.0, "volts").len(), 2);
}

/// An Eksigent nanoLC pump puts several samples in one index row: more samples than the run header counts, each with its own time. The trace was left out.
#[test]
fn a_pump_with_several_samples_in_an_index_row_is_a_trace() {
    let pressure = [
        vec![(0.0, 40.0), (0.01, 41.0), (0.03, 42.0)],
        vec![(0.05, 43.0)],
        // the clock of the pump steps back between these two
        vec![(0.0701, 45.0), (0.07, 44.0)],
        vec![(0.09, 46.0)],
    ];
    let flow = [vec![(0.0, 300.0), (0.01, 310.0)], vec![(0.03, 320.0)]];
    for version in [63, 64] {
        let mut f = RawWriter::memory(version, "synthetic");
        ms_run(&mut f, 3);
        f.sample_blocks("Eksigent NanoLC Flows Pc", "psi Pc", &pressure)
            .unwrap();
        f.sample_blocks("Eksigent NanoLC Flows Qb", "nl/min Qb", &flow)
            .unwrap();
        let raw = f.bytes_with(None, Checksum::Right);
        let mut r = reader(&raw).unwrap();
        let c = r.chromatogram(0, "Eksigent NanoLC Flows Pc").unwrap();
        assert_eq!(c.unit, "pascal");
        assert_eq!(c.time, [0.0, 0.01, 0.03, 0.05, 0.07, 0.0701, 0.09]);
        let psi: Vec<f64> = c.intensity.iter().map(|y| (y / 6894.757).round()).collect();
        assert_eq!(psi, [40.0, 41.0, 42.0, 43.0, 44.0, 45.0, 46.0]);
        let c = r.chromatogram(0, "Eksigent NanoLC Flows Qb").unwrap();
        assert_eq!(c.unit, "nl/min");
        assert_eq!(c.time, [0.0, 0.01, 0.03]);
        assert_eq!(c.intensity, [300.0, 310.0, 320.0]);
    }
}

/// A gas chromatograph run by Chrom-Card writes its one detector without a name, on an axis in mVolts that ends with a character never set. The file was refused.
#[test]
fn a_detector_without_a_name_is_read_in_millivolts() {
    let open = |axis: &str| {
        let mut f = RawWriter::memory(57, "synthetic");
        f.analog(&Analog {
            points: &UNEVEN,
            with_times: false,
            instrument: Instrument::Analog(["", "", "", "", "", "", "Minutes", axis, ""]),
            mass: (0.0, 0.0),
        })
        .unwrap();
        reader(&f.bytes_with(None, Checksum::Right))
    };
    for axis in ["mVolts", "mVolts:", "mVolts\u{b0}"] {
        let c = open(axis).unwrap().chromatogram(0, "Detector").unwrap();
        assert_eq!((c.unit.as_str(), &c.time), ("mV", &times()));
        assert_eq!(c.intensity, [300.0, 310.0, 305.0, 120.0, 90.0]);
    }
    assert!(open("something else").is_err());
}

#[test]
fn a_file_whose_ms_run_has_no_scan_opens_with_its_traces() {
    let specs = [spec("Sampler_Pressure", "bar"), spec("Pump_A", "bar")];
    for ms_first in [true, false] {
        let (raw, _) = build_raw_ms_last_listed(0, &specs, ms_first);
        let t = RawFileReader::open(&mut Cursor::new(&raw[..])).unwrap();
        assert_eq!(t.num_scans, 0);
        assert!(
            t.warnings.iter().any(|w| matches!(
                w,
                Warning::Skipped {
                    stage: "MS run",
                    ..
                }
            )),
            "{:?}",
            t.warnings
        );
        let mut r = reader(&raw).unwrap();
        for id in ["Sampler_Pressure", "Pump_A"] {
            assert_eq!(r.chromatogram(0, id).unwrap().time, times(), "{id}");
        }
    }
    // with nothing else in the file the refusal stays
    let (raw, _) = build_raw_ms_last_listed(0, &[], true);
    let e = reader(&raw).err().unwrap();
    assert_eq!(e.key, "err.file.rawUnfinished");
}
