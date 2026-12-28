//! A writer of `.sms` files with invented numbers (docs/agenti/varian-sms.md): a segment with the filament off, then one that scans.
use super::{put, MS_DATA, START};

pub const HEAD: usize = 0x42;
const SEGMENT: usize = 55;
pub const RECORD: usize = 39;
/// The scans of the first segment, empty, and of the second.
pub const EMPTY: usize = 3;
pub const FULL: usize = 9;

/// The peaks of full scan `n` as steps and counts: numbers of one, two, three and four bytes, and a step of zero.
pub fn peaks(n: u32) -> Vec<(u32, u32)> {
    let mut v: Vec<(u32, u32)> = (0..20).map(|i| (7 + i, 1 + (i * 11 + n) % 60)).collect();
    v[0].0 = 505;
    v.extend([
        (63, 64),
        (64, 16_383),
        (100, 16_384),
        (0, 5),
        (300, 5_000_000 + n),
    ]);
    v
}

/// The masses and counts a reader has to give for them.
pub fn read(n: u32) -> Vec<(f64, f64)> {
    let mut mass = 0;
    let one = |(step, counts): (u32, u32)| {
        mass += step;
        (f64::from(mass) / 10.0, f64::from(counts))
    };
    peaks(n).into_iter().map(one).collect()
}

fn number(v: u32, out: &mut Vec<u8>) {
    let more = [0x40, 0x4000, 0x40_0000]
        .iter()
        .filter(|&&m| v >= m)
        .count();
    let b = v.to_be_bytes();
    out.push(b[3 - more] | (more as u8) << 6);
    out.extend(&b[4 - more..]);
}

fn pack(peaks: &[(u32, u32)]) -> Vec<u8> {
    let mut out = Vec::new();
    for &(step, counts) in peaks.iter().chain([&(0, 0)]) {
        number(step, &mut out);
        number(counts, &mut out);
    }
    out
}

pub fn time(n: usize) -> f64 {
    n as f64 / 64.0
}

/// Where the records of the scans start in the file.
pub const RECORDS: usize = MS_DATA + HEAD + 2 * SEGMENT;

pub fn run() -> Vec<u8> {
    let n = EMPTY + FULL;
    let (mut records, mut data) = (Vec::new(), Vec::new());
    for k in 0..n {
        let own = k
            .checked_sub(EMPTY)
            .map(|i| peaks(i as u32))
            .unwrap_or_default();
        let packed = pack(&own);
        let mut r = [0; RECORD];
        put(&mut r, 0, &(packed.len() as u32).to_le_bytes());
        put(&mut r, 4, &(data.len() as u32).to_le_bytes());
        put(&mut r, 8, &(k as u32 + 1).to_le_bytes());
        put(&mut r, 12, &time(k).to_le_bytes());
        let on = u16::from(k >= EMPTY);
        put(&mut r, 20, &(12_500 * on).to_le_bytes());
        let total: u32 = own.iter().map(|p| p.1).sum();
        put(&mut r, 22, &total.to_le_bytes());
        put(&mut r, 26, &(400 * on).to_le_bytes());
        put(&mut r, 28, &(45 * on).to_le_bytes());
        let top = own.iter().map(|p| p.1).max().unwrap_or(0);
        put(&mut r, 32, &top.to_le_bytes());
        put(&mut r, 36, &(1 + on).to_le_bytes());
        records.extend(r);
        data.extend(packed);
    }
    let mut ms = vec![0; HEAD];
    put(&mut ms, 0x10, &START.to_le_bytes());
    put(&mut ms, 0x18, &2u16.to_le_bytes());
    put(&mut ms, 0x1E, &(n as u32).to_le_bytes());
    let scans = HEAD + 2 * SEGMENT;
    for (at, v) in [(0x2A, HEAD), (0x32, scans), (0x3A, scans + records.len())] {
        put(&mut ms, at, &(v as u32).to_le_bytes());
    }
    for (k, (from, to, most)) in [(0.0, 0.5, 0u32), (0.5, 2.0, 25_000)].iter().enumerate() {
        let mut s = [0; SEGMENT];
        put(&mut s, 0, &(k as u16 + 1).to_le_bytes());
        put(&mut s, 2, &f64::to_le_bytes(*from));
        put(&mut s, 10, &f64::to_le_bytes(*to));
        put(&mut s, 35, &most.to_le_bytes());
        ms.extend(s);
    }
    ms.extend(records);
    ms.extend(data);
    let mut method = vec![0; 54 + 2 * 649];
    put(&mut method, 54, b"DELAY");
    put(&mut method, 54 + 649, b"EI scan");
    let mut log = vec![0; 90];
    put(&mut log, 6, b"Mix 7");
    let mut program = vec![0; 0x90];
    put(&mut program, 2, b"MS Workstation");
    put(&mut program, 0x52, b"Version 6.1");
    let parts: [(&[u8], Vec<u8>); 4] = [
        (b"MSData", ms),
        (b"Method.0017.0028.0000", method),
        (b"ModAttr.0017.0028.0000", program),
        (b"InjectionLog", log),
    ];
    let mut b = vec![0; MS_DATA];
    put(&mut b, 0, &[0x1c, 0, 9, 3]);
    for (i, (name, part)) in parts.into_iter().enumerate() {
        let (e, from) = (38 + 50 * i, b.len());
        put(&mut b, e, &(from as u32).to_le_bytes());
        put(&mut b, e + 4, &((from + part.len()) as u32).to_le_bytes());
        put(&mut b, e + 18, name);
        b.extend(part);
    }
    b
}
