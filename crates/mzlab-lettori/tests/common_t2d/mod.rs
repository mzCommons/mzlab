//! A writer of `.t2d` files with invented numbers (docs/agenti/sciex-t2d.md).
#![allow(dead_code)]

use std::io::Write;

/// Where the packed counts start.
pub const DATA: usize = 484;

pub struct T2d {
    /// 1 linear, 2 reflector, 3 MS/MS.
    pub kind: i16,
    pub equation: i16,
    /// Time zero (ns), slope squared, bend and, for equation 3, the m/z of the precursor.
    pub coefficients: Vec<f64>,
    pub start: f64,
    pub step: f64,
    pub counts: Vec<f32>,
}

fn counts() -> Vec<f32> {
    let peak = |i: usize| if i % 97 == 40 { 500.5 } else { 0.0 };
    (0..600).map(|i| (i % 7) as f32 + peak(i)).collect()
}

/// A reflector spectrum from about m/z 900 on.
pub fn ms() -> T2d {
    T2d {
        kind: 2,
        equation: 1,
        coefficients: vec![150.0, 4e-6, 2e-5],
        start: 15_150.0,
        step: 0.5,
        counts: counts(),
    }
}

/// An MS/MS spectrum of the ion 1444, whose first two points come before time zero.
pub fn msms() -> T2d {
    T2d {
        kind: 3,
        equation: 3,
        coefficients: vec![30_000.0, 4e-6, -2e-3, 1444.0],
        start: 29_990.0,
        step: 5.0,
        counts: counts(),
    }
}

impl T2d {
    /// The m/z of point `i` by the law of the format: `s = x · (1 − bend · x)` with `x = √(m/z)`.
    pub fn mz(&self, i: usize) -> f64 {
        let c = &self.coefficients;
        let s = c[1].sqrt() * (self.start + i as f64 * self.step - c[0]);
        let bend = c[2] / c.get(3).map_or(1.0, |m| m.sqrt());
        ((1.0 - (1.0 - 4.0 * bend * s).sqrt()) / (2.0 * bend)).powi(2)
    }

    pub fn bytes(&self) -> Vec<u8> {
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        for y in &self.counts {
            z.write_all(&y.to_le_bytes()).unwrap();
        }
        let packed = z.finish().unwrap();
        let mut b = vec![0; DATA];
        let mut put = |at: usize, v: &[u8]| b[at..at + v.len()].copy_from_slice(v);
        put(0, &[0xF1, 0xB6, 0xA4, 0, 0x34, 0x12, 0x5A, 0xA5]);
        put(0xBC, &4321i32.to_le_bytes());
        put(0xC0, &self.kind.to_le_bytes());
        put(0xC8, &(self.counts.len() as i32).to_le_bytes());
        put(0xCC, &(packed.len() as i32).to_le_bytes());
        put(0xD0, &self.start.to_le_bytes());
        put(0xD8, &self.step.to_le_bytes());
        put(0x100, &1200i32.to_le_bytes());
        put(0x104, &30i32.to_le_bytes());
        // the calibration it started from (a time zero 7 ns later), then the one in use
        for (at, later) in [(0x108, 7.0), (0x15C, 0.0)] {
            put(at, &self.equation.to_le_bytes());
            put(at + 2, &(self.coefficients.len() as i16).to_le_bytes());
            for (k, c) in self.coefficients.iter().enumerate() {
                let c = if k == 0 { c + later } else { *c };
                put(at + 4 + 8 * k, &c.to_le_bytes());
            }
        }
        b.extend(packed);
        // the tail every file has after the counts
        b.extend([0u8; 28]);
        b
    }
}
