//! The streams of `PDA 3D Raw Data` with invented numbers, coded the way the instrument writes them (docs/agenti/shimadzu.md).
#![allow(dead_code)]

pub type Streams = Vec<(&'static str, Vec<u8>)>;

/// Wavelengths, nm × 100.
pub const WAVES: [u32; 6] = [20_000, 20_120, 20_240, 25_400, 30_050, 40_000];
/// First time and interval, ms.
pub const START: u32 = 1200;
pub const STEP: u32 = 600;
/// Values of a run: the real ones hold up to 256.
const RUN: usize = 4;

fn u32s(v: &[u32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

/// The counts (uAU) of spectrum `k`: every width of a difference, both signs.
pub fn counts(k: usize) -> [i64; 6] {
    let k = k as i64;
    [3 + k, -5 - k, 1900 + 7 * k, -240_000, 250_000_000 + k, 40]
}

/// A difference in as few bytes as hold it: the high half of the first byte is twice the bytes after it, plus one when negative.
fn coded(x: i64) -> Vec<u8> {
    let bytes = (1..=7).find(|b| x.abs() < 1i64 << (8 * b - 4)).unwrap();
    let bits = 8 * bytes - 4;
    let low = (x & ((1i64 << bits) - 1)) as u64;
    let code = 2 * (bytes as u64 - 1) + u64::from(x < 0);
    let all = (code << bits | low).to_be_bytes();
    all[8 - bytes..].to_vec()
}

/// A block of `values`: a head of 24 bytes and runs between two equal lengths.
pub fn block(values: &[i64]) -> Vec<u8> {
    let mut body = Vec::new();
    for run in values.chunks(RUN) {
        let mut before = 0;
        let mut b = Vec::new();
        for &v in run {
            b.extend(coded(v - before));
            before = v;
        }
        let len = (b.len() as u16).to_le_bytes();
        body.extend(len);
        body.extend(b);
        body.extend(len);
    }
    let size = 24 + body.len() as u32;
    let mut out = u32s(&[0x4352, 1, values.len() as u32, size, 0, 0]);
    out.extend(body);
    out
}

fn sum(b: &[u8]) -> u32 {
    let words = b
        .chunks(2)
        .map(|c| u32::from(c[0]) | u32::from(*c.get(1).unwrap_or(&0)) << 8);
    words.fold(0u32, u32::wrapping_add) & 0xffff
}

/// The storage of a detector with `n` spectra.
pub fn pda(n: usize) -> Streams {
    let raw: Vec<u8> = (0..n).flat_map(|k| block(&counts(k))).collect();
    let tops: Vec<i64> = (0..n)
        .map(|k| counts(k).into_iter().max().unwrap())
        .collect();
    let mut waves = u32s(&[WAVES.len() as u32]);
    waves.extend(u32s(&WAVES));
    let end = START + STEP * n as u32;
    let mut status = u32s(&[1, n as u32, WAVES[0], WAVES[5], START, end, STEP, 0, 0]);
    status.extend(b"mAU\0");
    status.resize(404, 0);
    let mut check = [0u32; 28];
    (check[12], check[14]) = (sum(&raw), raw.len() as u32);
    vec![
        ("PDA 3D Raw Data/3D Raw Data", raw),
        ("PDA 3D Raw Data/Max Plot", block(&tops)),
        ("PDA 3D Raw Data/Wavelength Table", waves),
        ("PDA 3D Raw Data/Status", status),
        ("PDA 3D Raw Data/CheckSum", u32s(&check)),
    ]
}

/// The stream `name` of `s`, to change it.
pub fn stream<'a>(s: &'a mut Streams, name: &str) -> &'a mut Vec<u8> {
    let at = |p: &str| p.rsplit('/').next() == Some(name);
    &mut s.iter_mut().find(|(p, _)| at(p)).unwrap().1
}
