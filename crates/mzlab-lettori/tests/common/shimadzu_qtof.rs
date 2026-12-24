//! Synthetic Q-TOF `.lcd` containers (`QTFL RawData`): invented numbers, written the way the real files lay them out (docs/agenti/shimadzu-qtof.md). `tools/shimadzu_sintetico.py` writes the same layout for the page.
#![allow(dead_code)]

use super::ole::ole;

/// The √m/z is `t / 10^13` for a raw time `t` in the first table; each later table is 20 ppm further.
pub const SLOPE: f64 = 1e-13;
const BIN: u64 = 1 << 32;
const BLOCK: u64 = 512;
const WINDOW: (u64, u64) = (100, 400);

/// What a synthetic run holds.
#[derive(Clone, Copy)]
pub struct Run {
    pub cycles: u32,
    /// Each survey scan is followed by a dependent scan of its second peak.
    pub dependent: bool,
    pub negative: bool,
    pub profile: bool,
    /// The run was corrected after the acquisition: its times are 40 ppm longer.
    pub corrected: bool,
}

pub const RUN: Run = Run {
    cycles: 4,
    dependent: true,
    negative: false,
    profile: true,
    corrected: false,
};

fn varint(mut v: u64) -> Vec<u8> {
    let mut b = Vec::new();
    while v > 127 {
        b.push(v as u8 | 0x80);
        v >>= 7;
    }
    b.push(v as u8);
    b
}

/// An integer field of a message.
fn int(field: u64, v: u64) -> Vec<u8> {
    [varint(field << 3), varint(v)].concat()
}

/// A field that is a message.
fn sub(field: u64, parts: &[Vec<u8>]) -> Vec<u8> {
    let b = parts.concat();
    [varint(field << 3 | 2), varint(b.len() as u64), b].concat()
}

fn double(field: u64, v: f64) -> Vec<u8> {
    [varint(field << 3 | 1), v.to_le_bytes().to_vec()].concat()
}

/// The bin of an m/z, by the first table.
pub fn bin(mz: f64) -> u64 {
    (mz.sqrt() / SLOPE / BIN as f64).round() as u64
}

/// The peaks of a scan: first bin and raw intensities of three bins.
fn peaks(cycle: u32, level: u8) -> Vec<(u64, [u32; 3])> {
    let list: &[f64] = if level == 1 {
        &[150.0, 220.0]
    } else {
        &[121.0]
    };
    list.iter()
        .zip(1u32..)
        .map(|(m, k)| {
            (
                bin(*m) + u64::from(cycle),
                [20 * k, 1000 * k + cycle, 40 * k],
            )
        })
        .collect()
}

struct Scan {
    index: u32,
    cycle: u32,
    level: u8,
}

fn head(s: &Scan, profile: bool, width: u8, size: usize) -> Vec<u8> {
    let mut h = vec![0u8; 64];
    let mut put = |at: usize, v: u32| h[at..at + 4].copy_from_slice(&v.to_le_bytes());
    let (first, last) = (bin(WINDOW.0 as f64), bin(WINDOW.1 as f64));
    put(0, s.cycle);
    put(0x14, s.index);
    put(0x18, size as u32);
    put(0x1C, u32::from(s.level) << 16 | u32::from(s.level));
    put(0x20, u32::from(profile) << 16);
    put(0x24, u32::from(width));
    put(0x28, first as u32);
    put(0x2C, last as u32);
    put(0x30, (first / BLOCK) as u32);
    put(0x34, (last / BLOCK + 1) as u32);
    h
}

fn profile(s: &Scan) -> Vec<u8> {
    let (first, last) = (
        bin(WINDOW.0 as f64) / BLOCK,
        bin(WINDOW.1 as f64) / BLOCK + 1,
    );
    let mut b = vec![0u8; 16 + (2 * (last - first)).div_ceil(16) as usize * 16];
    let mut word = |v: u32| b.extend_from_slice(&v.to_le_bytes()[..3]);
    let mut at = first * BLOCK;
    let mut empty = |to: u64, at: &mut u64, word: &mut dyn FnMut(u32)| {
        while *at < to {
            let n = (to - *at).min(256);
            word(0x80_0000 | (n - 1) as u32);
            *at += n;
        }
    };
    for (start, y) in peaks(s.cycle, s.level) {
        empty(start, &mut at, &mut word);
        word(2);
        y.iter().for_each(|&y| word(y));
        at += 3;
    }
    empty(last * BLOCK, &mut at, &mut word);
    [head(s, true, 3, b.len()), b].concat()
}

fn centroid(s: &Scan) -> Vec<u8> {
    let p = peaks(s.cycle, s.level);
    let times = p.iter().flat_map(|p| ((p.0 + 1) * BIN).to_le_bytes());
    let values = p.iter().flat_map(|p| p.1[1].to_le_bytes());
    let b: Vec<u8> = times.chain(values).collect();
    [head(s, false, 4, b.len()), b].concat()
}

fn parameters(r: &Run) -> Vec<u8> {
    let levels = 1..=1 + u64::from(r.dependent);
    let nano = |v: u64| v * 1_000_000_000;
    let events: Vec<_> = levels
        .clone()
        .map(|l| {
            let mut e = vec![int(10, 70 + l), int(30, l)];
            if !r.negative {
                e.push(int(20, 1));
            }
            e.extend([
                int(80, nano(WINDOW.0)),
                int(90, nano(WINDOW.1)),
                int(140, 50),
            ]);
            sub(10, &e)
        })
        .collect();
    let numbers: Vec<_> = levels
        .map(|l| sub(10, &[int(10, 70 + l), int(20, l)]))
        .collect();
    [vec![0u8; 64], sub(80, &numbers), sub(120, &events)].concat()
}

/// Three tables for each polarity; a later table and the negative ones are not the first.
fn tables() -> Vec<u8> {
    let table = |field: u64, k: u64| {
        let points = [100u64, 225, 400].map(|mz| {
            let t = (mz as f64).sqrt() / SLOPE;
            let mz = mz * 1_000_000_000;
            sub(20, &[int(10, mz + mz / 50_000 * k), int(20, t as u64)])
        });
        sub(field, &points)
    };
    [10, 20]
        .iter()
        .flat_map(|f| (0..3).flat_map(move |k| table(*f, k)))
        .collect()
}

fn dda(r: &Run) -> Vec<u8> {
    let scans: Vec<_> = (1..=u64::from(r.cycles))
        .map(|c| {
            let y = 2000 + c;
            // the precursor is written 0.004 from its peak: the reader takes the peak
            let t = (bin(220.0) + c + 1) as f64 * BIN as f64 * SLOPE;
            let ion = [int(10, ((t * t + 0.004) * 1e9) as u64), int(20, y)];
            sub(60, &[int(30, 2 * c), int(40, c), sub(70, &ion)])
        })
        .collect();
    sub(10, &scans)
}

/// The container of `r`.
pub fn lcd_qtof_run(r: Run) -> Vec<u8> {
    lcd_qtof_with(r, Vec::new())
}

/// The same container with more streams.
pub fn lcd_qtof_with(r: Run, more: Vec<(&str, Vec<u8>)>) -> Vec<u8> {
    let per = 1 + u32::from(r.dependent);
    let (mut p, mut c, mut pi, mut ci, mut times, mut sums) =
        (vec![], vec![], vec![], vec![], vec![], vec![]);
    for index in 0..r.cycles * per {
        let s = Scan {
            index,
            cycle: index / per + 1,
            level: (index % per) as u8 + 1,
        };
        for (out, at) in [(&mut pi, p.len()), (&mut ci, c.len())] {
            out.extend((at as u64).to_le_bytes());
            out.extend([0u8; 12]);
            out.extend(u32::from(s.level).to_le_bytes());
        }
        if r.profile {
            p.extend(profile(&s));
        }
        c.extend(centroid(&s));
        times.extend((600 * index).to_le_bytes());
        times.extend([0u8; 8]);
        let sum: u32 = peaks(s.cycle, s.level).iter().flat_map(|p| p.1).sum();
        sums.extend(u64::from(sum).to_le_bytes());
    }
    let polarity = if r.negative { 20 } else { 10 };
    let line = sub(10, &[double(10, 0.0), double(20, 1.0 + 40e-6)]);
    let correction = sub(30, &[sub(polarity, &[line])]);
    let mut all = vec![
        ("Mass Raw Data/MS Raw Data", Vec::new()),
        ("TLM Raw Data/MS Raw Data", Vec::new()),
        ("QTFL RawData/Profile Data", p),
        ("QTFL RawData/Profile Index", pi),
        ("QTFL RawData/Profile TIC", sums),
        ("QTFL RawData/Centroid Data", c),
        ("QTFL RawData/Centroid Index", ci),
        ("QTFL RawData/Retention Time", times),
        ("QTFL RawData/Mass Parameters", parameters(&r)),
        (
            "QTFL RawData/DDA",
            if r.dependent { dda(&r) } else { Vec::new() },
        ),
        ("LCMSQTOF Tuning/TOF Calibration Table", tables()),
        (
            "Mass Data Load Format/Mass Correction Cache",
            if r.corrected { correction } else { Vec::new() },
        ),
    ];
    all.extend(more);
    ole(&all)
}
