//! A writer of ELEMENT `.dat` files with invented numbers (docs/agenti/element-dat.md).
#![allow(dead_code)]

pub const START: u32 = 1_600_000_000;
/// Masses the magnet is set to with the voltages of the scan.
pub const MASSES: [f64; 3] = [206.0, 207.0, 238.0];
/// Bytes before the first scan.
pub const FIRST: usize = 746;

pub struct Run {
    pub scans: usize,
    /// Resolution of each scan.
    pub resolution: fn(usize) -> u32,
    /// Leaves the last mass out of the counter: its signal is too high (`flag` 4).
    pub tripped: fn(usize) -> bool,
    pub faraday: bool,
}

pub fn run() -> Run {
    Run {
        scans: 12,
        resolution: |_| 300,
        tripped: |k| k == 5,
        faraday: true,
    }
}

/// Milliseconds of scan `k`.
pub fn time(k: usize) -> u32 {
    120 * (k as u32 + 1)
}

/// The two readings of mass `m` in scan `k`: 16 bits and an exponent.
pub fn reading(k: usize, m: usize, second: bool) -> (u32, u32) {
    (
        (1_000 * (m as u32 + 1) + 10 * k as u32 + u32::from(second)),
        m as u32 * 2,
    )
}

const EDAC: u32 = 209_715;
const MAGNET: u32 = 205 << 18;

fn data(detector: u32, flag: u32, (value, exponent): (u32, u32)) -> u32 {
    1 << 28 | flag << 24 | detector << 20 | exponent << 16 | value
}

impl Run {
    fn scan(&self, k: usize) -> Vec<u32> {
        let mut h = vec![0u32; 47];
        h[..10].copy_from_slice(&[1, 24, 3, 13, 14, 15, 2, 188, 48, k as u32 + 1]);
        (h[12], h[18], h[19]) = (1_500, time(k) - 120, time(k));
        (h[27], h[31], h[34]) = ((self.resolution)(k), EDAC, 400_000);
        (h[44], h[45], h[46]) = (0xC000_0000, 0xB000_0000, 0x3000_1388);
        for (m, mz) in MASSES.into_iter().enumerate() {
            if m == 1 {
                // from here on 10 ms a reading
                h.push(0x3000_2710);
            }
            for second in [false, true] {
                h.push(2 << 28 | MAGNET);
                let volts = 205.0 * f64::from(EDAC) * 1_000.0 / mz;
                h.push(4 << 28 | volts as u32);
                let r = reading(k, m, second);
                h.push(data(1, if m == 2 && (self.tripped)(k) { 4 } else { 0 }, r));
                h.push(data(0, 0, (r.0 / 8, 0)));
                let (on, y) = if self.faraday && m == 2 {
                    (0, r.0 / 4)
                } else {
                    (4, 0)
                };
                h.push(data(8, on, (y, 0)));
            }
            h.push((8 << 28) | (16 * (m as u32 + 1)));
        }
        h.push(0xF000_0000);
        h
    }

    /// Where each scan starts.
    pub fn starts(&self) -> Vec<usize> {
        let mut at = FIRST;
        (0..self.scans)
            .map(|k| {
                let here = at;
                at += 4 * self.scan(k).len();
                here
            })
            .collect()
    }

    pub fn bytes(&self) -> Vec<u8> {
        let mut b: Vec<u8> = "CHdrFile"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        b.resize(FIRST, 0);
        for k in 0..self.scans {
            b.extend(self.scan(k).iter().flat_map(|w| w.to_le_bytes()));
        }
        let index = b.len() as u32;
        let mut put =
            |k: usize, v: u32| b[16 + 4 * k..20 + 4 * k].copy_from_slice(&v.to_le_bytes());
        put(33, index);
        put(39, self.scans as u32);
        put(40, START);
        b.extend([0; 4]);
        b.extend(self.starts().iter().flat_map(|&s| (s as u32).to_le_bytes()));
        b.extend([0; 8]);
        b
    }
}
