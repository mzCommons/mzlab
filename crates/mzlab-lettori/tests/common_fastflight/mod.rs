//! A run of a FastFlight digitizer with invented numbers: `.FFC`, `.FFT` and the `.mzcal` a user writes (docs/agenti/fastflight.md).
#![allow(dead_code)]

/// √(m/z) = A + B · channel.
const A: f64 = 5.0;
const B: f64 = 0.01;
/// The constant the digitizer adds, and the channels with counts of a spectrum: two frames of eight.
pub const ZERO: u32 = 300_000;
pub const CHANNELS: u32 = 16;
/// (channel, counts), the peaks of every spectrum.
pub const PEAKS: [(u32, u32); 4] = [(4, 200), (5, 900), (6, 300), (12, 50)];
pub const SPECTRA: u32 = 3;
/// Clock ticks from the start of a spectrum to the time of the index.
const LATE: u32 = 30;
const HEAD: usize = 64;

pub fn mz(channel: u32) -> f64 {
    let root = A + B * f64::from(channel);
    root * root
}

/// The time of spectrum `k`, in ticks of 2.5 ms.
pub fn ticks(k: u32) -> u32 {
    400 * (k + 1)
}

pub fn total(k: u32) -> u32 {
    1450 + k
}

fn counts(channel: u32) -> u32 {
    PEAKS.iter().find(|p| p.0 == channel).map_or(0, |p| p.1)
}

/// The bytes of spectrum `k`.
pub fn spectrum(k: u32) -> Vec<u8> {
    let clock = ticks(k) - LATE;
    let mut first = vec![clock, 0xFF_8000, 0, 0xFF_0000, clock];
    first.extend((1..8).map(|c| ZERO + counts(c)));
    let mut last = vec![0xFF_8000, 8, 0xFF_0000];
    last.extend((8..=CHANNELS).map(|c| ZERO + counts(c)));
    last.extend([total(k), 0]);
    let mut out = Vec::new();
    for (flags, words) in [(0x4000, first), (0x8000, last)] {
        let head = 0xFF_0000 | flags | (words.len() as u32 + 2);
        for w in [0xFF_FFFF, head].into_iter().chain(words) {
            out.extend(&w.to_le_bytes()[..3]);
        }
    }
    out
}

pub fn fft() -> Vec<u8> {
    let mut out = vec![0; HEAD];
    (0..SPECTRA).for_each(|k| out.extend(spectrum(k)));
    out
}

pub fn ffc() -> Vec<u8> {
    let mut out = 3600u32.to_le_bytes().to_vec();
    let bytes = spectrum(0).len();
    for k in 0..SPECTRA {
        // the length of the first record is too long, as in the files of the instrument
        let length = if k == 0 { bytes + HEAD } else { bytes };
        for v in [0, ticks(k), length as u32] {
            out.extend(v.to_le_bytes());
        }
        let offset = HEAD + k as usize * bytes;
        for v in [u64::from(total(k)), offset as u64, 0] {
            out.extend(v.to_le_bytes());
        }
    }
    out
}

pub fn mzcal() -> Vec<u8> {
    let line = |c: u32| format!("{c}\t{}\n", mz(c));
    format!("# channel, m/z\n{}{}", line(2), line(14)).into_bytes()
}

/// The three files of the run `stem`.
pub fn set(stem: &str) -> Vec<(String, Vec<u8>)> {
    vec![
        (format!("{stem}.FFC"), ffc()),
        (format!("{stem}.FFT"), fft()),
        (format!("{stem}.mzcal"), mzcal()),
    ]
}
