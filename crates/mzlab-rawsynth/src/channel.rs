//! The controllers that hold no mass spectra: a sampled signal, a UV detector, a diode array. Each is its data, then the chain of blocks of an MS run without
//! the blocks only an MS run has.
use crate::bytes::{put_f64, put_u32, put_u64};
use crate::head::Device;
use crate::index::{run_header, Addresses, RunFacts};
use crate::writer::{run_header_len, Instrument};

/// The counts per absorbance unit the instruments write.
pub const COUNTS_PER_AU: f64 = 1e6;

/// The packet codes: a diode-array spectrum, values with their time, evenly spaced values.
const SPECTRUM: u32 = 10;
const TIMED: u32 = 12;
const EVEN: u32 = 13;

/// An analog controller: one value per point, with its time when `with_times` (16 bytes a point), else 8 bytes a point.
pub struct Analog<'a> {
    pub points: &'a [(f64, f64)],
    pub with_times: bool,
    pub instrument: Instrument<'a>,
    pub mass: (f64, f64),
}

/// A diode-array controller: one spectrum per instant, `rows` in counts ([`COUNTS_PER_AU`] per absorbance unit) over `nm` (first, last, step).
pub struct Pda<'a> {
    pub times: &'a [f64],
    pub nm: (f64, f64, f64),
    pub rows: &'a [Vec<i32>],
}

/// An index entry of a channel.
struct Row {
    kind: u32,
    /// Values per sample: of a detector, then of an A/D converter.
    channels: [u32; 2],
    even: bool,
    rate: f64,
    t: f64,
    /// The shortest and the longest wavelength.
    nm: (f64, f64),
    /// The value of a sampled signal, the sum of a spectrum.
    total: f64,
    offset: u64,
}

impl Row {
    /// 72 bytes from version 64 on, 64 before; `i` counts from 0.
    fn bytes(&self, version: u32, i: usize) -> Vec<u8> {
        let mut b = Vec::with_capacity(72);
        let wide = version >= 64;
        let old = if wide { 0 } else { self.offset as u32 };
        let [n, inputs] = self.channels;
        for x in [
            old,
            i as u32 + 1,
            self.kind,
            n,
            inputs,
            u32::from(self.even),
        ] {
            put_u32(&mut b, x);
        }
        for x in [self.rate, self.t, self.nm.0, self.nm.1, self.total] {
            put_f64(&mut b, x);
        }
        if wide {
            put_u64(&mut b, self.offset);
        }
        b
    }
}

/// A controller ready to be written.
pub(crate) struct Channel<'a> {
    pub device: Device,
    data: Vec<u8>,
    rows: Vec<Row>,
    instrument: Instrument<'a>,
    range: (f64, f64),
}

impl Channel<'_> {
    /// The whole controller, `place`th of the file, from byte `data`: values, run header, strings, empty logs, index; and the run-header address.
    pub fn chain(&self, version: u32, data: u64, place: u32) -> (Vec<u8>, u64) {
        let mut b = self.data.clone();
        let rh = data + b.len() as u64;
        let inst = self.instrument.bytes();
        let log = rh + run_header_len(version) + inst.len() as u64 + 4;
        let time = |r: Option<&Row>| r.map_or(0.0, |r| r.t);
        let facts = RunFacts {
            scans: self.rows.len() as u32,
            events: 0,
            trailers: 0,
            status: 0,
            errors: 0,
            largest: self.rows.iter().map(|r| r.total).fold(0.0, f64::max),
            mass: self.range,
            decimals: 2,
            times: (time(self.rows.first()), time(self.rows.last())),
            device: (self.device, place),
        };
        let at = Addresses {
            index: log + 4,
            data,
            status: log,
            errors: log,
            own: rh,
            ..Addresses::default()
        };
        b.extend(run_header(version, &facts, &at));
        b.extend(inst);
        // no status fields, no errors
        b.extend([0u8; 8]);
        for (i, r) in self.rows.iter().enumerate() {
            b.extend(r.bytes(version, i));
        }
        (b, rh)
    }
}

impl<'a> Analog<'a> {
    pub(crate) fn channel(&self) -> Channel<'a> {
        let (mut data, mut rows) = (Vec::new(), Vec::new());
        for &(t, y) in self.points {
            rows.push(Row {
                kind: if self.with_times { TIMED } else { EVEN },
                channels: [1, 1],
                even: !self.with_times,
                rate: 0.0,
                t,
                nm: (0.0, 0.0),
                total: y,
                offset: data.len() as u64,
            });
            put_f64(&mut data, y);
            if self.with_times {
                put_f64(&mut data, t);
            }
        }
        Channel {
            device: if self.with_times {
                Device::Uv
            } else {
                Device::Analog
            },
            data,
            rows,
            instrument: self.instrument,
            range: self.mass,
        }
    }
}

impl Pda<'_> {
    /// Each spectrum is its counts, then a closing record; the index points at the record.
    pub(crate) fn channel(&self) -> Channel<'static> {
        let (lo, hi, step) = self.nm;
        let (mut data, mut rows) = (Vec::new(), Vec::new());
        for (&t, row) in self.times.iter().zip(self.rows) {
            let start = data.len() as u64;
            for v in row {
                data.extend(v.to_le_bytes());
            }
            rows.push(Row {
                kind: SPECTRUM,
                channels: [1, 1],
                even: true,
                rate: 1.0,
                t,
                nm: (lo, hi),
                total: row.iter().map(|&v| f64::from(v)).sum(),
                offset: data.len() as u64,
            });
            for x in [1, lo as u32, hi as u32, 0] {
                put_u32(&mut data, x);
            }
            for x in [lo, hi, step, lo, 0.0, COUNTS_PER_AU] {
                put_f64(&mut data, x);
            }
            put_u32(&mut data, row.len() as u32);
            put_u32(&mut data, 0);
            put_u64(&mut data, start);
        }
        Channel {
            device: Device::Pda,
            data,
            rows,
            instrument: Instrument::Ms(["Dionex", "Master Device", "", "", ""]),
            range: (lo, hi),
        }
    }
}

/// A nanoLC pump whose index rows stand for one sample or more: each row is its samples, a value and its time each. The label is the unit, then the code that
/// ends the name.
pub(crate) fn sample_blocks<'a>(
    name: &'a str,
    label: &'a str,
    rows_of: &[Vec<(f64, f64)>],
) -> Channel<'a> {
    let (mut data, mut rows) = (Vec::new(), Vec::new());
    for block in rows_of {
        rows.push(Row {
            kind: EVEN,
            channels: [block.len() as u32, 2],
            even: true,
            rate: 0.0,
            t: block.first().map_or(0.0, |p| p.0),
            nm: (0.0, 0.0),
            total: 0.0,
            offset: data.len() as u64,
        });
        for &(t, y) in block {
            put_f64(&mut data, y);
            put_f64(&mut data, t);
        }
    }
    Channel {
        device: Device::Analog,
        data,
        rows,
        instrument: Instrument::Analog([
            name,
            "",
            "<serial number>",
            "<sw rev>",
            "",
            "",
            "",
            label,
            "",
        ]),
        range: (0.0, 0.0),
    }
}

/// A UV detector with several channels in one sample; the sampling rate is that of evenly spaced points.
pub(crate) fn uv_channels(points: &[(f64, Vec<f64>)]) -> Channel<'static> {
    let (mut data, mut rows) = (Vec::new(), Vec::new());
    let span = points.last().map_or(0.0, |p| p.0) - points.first().map_or(0.0, |p| p.0);
    let rate = (points.len().max(2) - 1) as f64 / (60.0 * span);
    for (t, values) in points {
        rows.push(Row {
            kind: TIMED,
            channels: [values.len() as u32; 2],
            even: true,
            rate: if rate.is_finite() { rate } else { 10.0 },
            t: *t,
            nm: (520.0, 520.0),
            total: 0.0,
            offset: data.len() as u64,
        });
        for &v in values {
            put_f64(&mut data, v);
        }
    }
    Channel {
        device: Device::Uv,
        data,
        rows,
        instrument: Instrument::Ms(["Thermo", "Accela PDA Detector", "", "", ""]),
        range: (520.0, 520.0),
    }
}

/// The A/D converter of the mass spectrometer: the volts of its inputs at the time of each scan, under the name of the instrument.
/// With `axis`, a pump that writes the same layout and titles its value axis.
pub(crate) fn analog_inputs(
    points: &[(f64, Vec<f64>)],
    axis: Option<&'static str>,
) -> Channel<'static> {
    let mut c = uv_channels(points);
    for r in &mut c.rows {
        (r.kind, r.channels[0], r.even, r.rate) = (EVEN, 1, false, 0.0);
    }
    let strings = [
        "Synthetic Orbitrap",
        "Orbitrap",
        "slot 1",
        "1.0",
        "rev. 1",
        "",
        "time",
        axis.unwrap_or("volts"),
        "",
    ];
    c.device = Device::Analog;
    c.instrument = Instrument::Analog(strings);
    c
}
