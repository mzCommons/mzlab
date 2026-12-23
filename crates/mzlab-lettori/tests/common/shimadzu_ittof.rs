//! Synthetic LCMS-IT-TOF `.lcd` containers (`TTFL Raw Data`): invented numbers, laid out as the real files are (docs/agenti/shimadzu-ittof.md). `tools/shimadzu_sintetico.py`
//! writes the same layout for the page.
#![allow(dead_code)]

use super::ole::ole;

/// √(m/z) = OFFSET + SLOPE x sample in the positive table; the negative one is 1 % slower.
pub const OFFSET: f64 = 0.1;
pub const SLOPE: f64 = 1e-3;
pub const NEGATIVE: f64 = 1.01;
/// First sample and samples of the time axis.
pub const START: u32 = 9_000;
pub const SAMPLES: u32 = 20_000;
/// The invented precursor.
pub const ION: f64 = 321.5;
/// Samples of the two peaks of every scan, from the start of the axis, and their stored counts in the first cycle.
pub const PEAKS: [u32; 2] = [3_000, 8_000];
pub const COUNTS: [[u16; 3]; 2] = [[10, 50, 20], [30, 200, 40]];

/// The m/z of a sample from the start of the axis.
pub fn mz(sample: f64, negative: bool) -> f64 {
    let slow = if negative { NEGATIVE } else { 1.0 };
    (OFFSET + SLOPE * (f64::from(START) + sample) / slow).powi(2)
}

fn put(b: &mut [u8], at: usize, v: &[u8]) {
    b[at..at + v.len()].copy_from_slice(v);
}

/// One event of the synthetic method: polarity, level and what the counts are multiplied by.
#[derive(Clone, Copy)]
pub struct Ev {
    pub negative: bool,
    pub level: u16,
    pub scale: u16,
}

pub const MS: Ev = Ev {
    negative: false,
    level: 1,
    scale: 128,
};
pub const MS2: Ev = Ev {
    level: 2,
    scale: 200,
    ..MS
};
pub const MS_NEG: Ev = Ev {
    negative: true,
    ..MS
};

/// The block of one scan: the counts of `COUNTS`, one more in each later cycle.
fn block(index: u32, cycle: u32, event: u16, e: Ev) -> Vec<u8> {
    let counts = COUNTS.map(|p| p.map(|n| n + cycle as u16));
    let words = [
        vec![PEAKS[0] as u16, 0x8003],
        counts[0].to_vec(),
        vec![(PEAKS[1] - PEAKS[0] - 3) as u16, 0x8003],
        counts[1].to_vec(),
        vec![(SAMPLES - PEAKS[1] - 3) as u16, 0x8000],
    ]
    .concat();
    let sum: u64 = counts.iter().flatten().map(|&n| u64::from(n)).sum();
    let mut b = vec![0u8; 256];
    let start = 1_500 + 2_000 * cycle;
    put(&mut b, 0, &index.to_le_bytes());
    put(&mut b, 4, &cycle.to_le_bytes());
    put(&mut b, 8, &start.to_le_bytes());
    put(&mut b, 12, &(start + 300 * u32::from(event)).to_le_bytes());
    put(&mut b, 16, &event.to_le_bytes());
    put(&mut b, 20, &u16::from(e.negative).to_le_bytes());
    put(&mut b, 22, &e.level.to_le_bytes());
    // the field of the precursor holds another number in a survey scan
    let ion = if e.level > 1 { ION } else { 77.7 };
    b[49] = if e.level > 1 { 2 } else { 0 };
    put(&mut b, 144, &SAMPLES.to_le_bytes());
    put(&mut b, 148, &START.to_le_bytes());
    put(&mut b, 154, &e.scale.to_le_bytes());
    put(&mut b, 164, &(words.len() as u32).to_le_bytes());
    put(&mut b, 168, &(sum * u64::from(e.scale)).to_le_bytes());
    put(&mut b, 176, &((ion * 1e4) as u32).to_le_bytes());
    b.extend(words.iter().flat_map(|w| w.to_le_bytes()));
    b
}

/// The tuning: five invented ions per polarity and their flight times.
fn tuning() -> Vec<u8> {
    let mut b = vec![0u8; 8_000];
    for (table, slow) in [(3_022, 1.0), (3_022 + 4_334, NEGATIVE)] {
        for (k, m) in [150.0f64, 300.0, 450.0, 600.0, 750.0].iter().enumerate() {
            put(&mut b, table + 4 * k, &((m * 1e5) as u32).to_le_bytes());
            let t = (m.sqrt() - OFFSET) / SLOPE * slow;
            put(&mut b, table + 128 + 8 * k, &t.to_le_bytes());
        }
    }
    b
}

/// The method: the range of each event.
fn parameters(events: &[Ev]) -> Vec<u8> {
    let mut b = vec![0u8; 18_144 + 6_144 * events.len()];
    for k in 0..events.len() {
        let at = 18_144 + 6_144 * k;
        put(&mut b, at + 24, &(90 * 10_000u32).to_le_bytes());
        put(&mut b, at + 28, &(800 * 10_000u32).to_le_bytes());
    }
    b
}

fn property() -> Vec<u8> {
    let mut b = vec![0u8; 3_000];
    for (at, t) in [
        (4, "3.00"),
        (20, "personQ"),
        (150, "3.99"),
        (196, "7"),
        (210, "Sample A"),
        (242, "id-1"),
        (338, "operatorXyz"),
        (652, "C:\\people\\personQ\\a.lcd"),
        (908, "C:\\people\\personQ\\way.lcm"),
    ] {
        put(&mut b, at, t.as_bytes());
    }
    // 2021-03-04T05:06:07
    put(&mut b, 52, &132_593_079_670_000_000u64.to_le_bytes());
    b
}

/// `cycles` cycles of `events`, with the streams `more`; `drop` names one stream to leave out.
pub fn lcd_ittof_of(cycles: u32, events: &[Ev], more: Vec<(&str, Vec<u8>)>, drop: &str) -> Vec<u8> {
    let (mut raw, mut offsets, mut index) = (Vec::new(), Vec::new(), 0u32);
    for cycle in 0..cycles {
        for (k, e) in events.iter().enumerate() {
            offsets.extend((raw.len() as u32).to_le_bytes());
            offsets.extend([0u8; 4]);
            offsets.extend(cycle.to_le_bytes());
            offsets.extend((-1i32).to_le_bytes());
            raw.extend(block(index, cycle, k as u16, *e));
            index += 1;
        }
    }
    let mut streams = vec![
        ("File Property", property()),
        ("Mass Raw Data/MS Raw Data", Vec::new()),
        ("TTFL Tuning/Tuning Result 01", tuning()),
        ("TTFL Instrument Param/MS Parameter", parameters(events)),
        ("TTFL Raw Data/Data Index", offsets),
        ("TTFL Raw Data/MS Raw Data", raw),
    ];
    streams.extend(more);
    streams.retain(|s| s.0 != drop);
    ole(&streams)
}

/// A run of survey and MS2 scans of both polarities.
pub fn lcd_ittof(cycles: u32) -> Vec<u8> {
    lcd_ittof_of(cycles, &[MS, MS2, MS_NEG], Vec::new(), "")
}
