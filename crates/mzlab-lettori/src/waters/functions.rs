//! `_FUNCTNS.INF`: one 416-byte record per acquisition function (scan time, dwell times, the acquisition range or the 32 slots of channels).

use super::folder::{f32_at, u16_at};
use mzlab_core::error::Result;
use mzlab_core::readers::Limits;

const RECORD: usize = 416;
const SLOTS: usize = 32;

#[derive(Debug, Clone)]
pub(super) struct Function {
    /// 1-based, the `nnn` of `_FUNCnnn.*`.
    pub(super) indice: u32,
    pub(super) kind: u8,
    pub(super) below: u8,
    /// Seconds per scan cycle (`+0x002`).
    pub(super) cycle_s: f32,
    pub(super) tof_depth: u16,
    /// Slots of channels: Q1 (`+0xA0`), Q3 (`+0x120`) and dwell time in seconds (`+0x20`); only the slots with Q1 > 0 are channels.
    pub(super) q1: Vec<f32>,
    pub(super) q3: Vec<f32>,
    pub(super) dwell_s: Vec<f32>,
}

impl Function {
    /// Channels of a function of SIR or MRM (the low nibble of the type is 9).
    pub(super) fn mirato(&self) -> bool {
        self.kind & 0x0F == 9
    }

    /// The spectra of a diode array: wavelengths where a mass function has m/z (`uv.rs`).
    pub(super) fn optical(&self) -> bool {
        self.kind & 0x1F == 0x0C
    }

    /// A function whose scans are mass spectra.
    pub(super) fn scanning(&self) -> bool {
        !self.mirato() && !self.optical()
    }

    /// Bit 7 of the subtype marks the function of the lock mass (the reference).
    pub(super) fn riferimento(&self) -> bool {
        self.scanning() && self.below & 0x80 != 0
    }

    /// The sign of the ion mode, bits 5 to 9 of the first word: 1 EI-, 2/3 CI, 4/5 FAB, 6/7 thermospray (DART too), 8/9 electrospray, 10/11 atmospheric
    /// pressure, 12/13 laser; the odd ones are negative. 0 is EI+ and also what an unset record holds, so it says nothing.
    pub(super) fn polarity(&self) -> Option<i8> {
        let mode = (u16::from_le_bytes([self.kind, self.below]) >> 5) & 0x1F;
        match mode {
            1..=13 if !self.optical() => Some(if mode.is_multiple_of(2) { 1 } else { -1 }),
            _ => None,
        }
    }

    /// Acquisition range of a scanning function.
    pub(super) fn interval(&self) -> Option<(f64, f64)> {
        let (a, b) = (*self.q1.first()?, *self.q3.first()?);
        (a.is_finite() && b.is_finite() && a > 0.0 && b > a).then_some((a as f64, b as f64))
    }

    /// The channels as (Q1, Q3, dwell s), slots with Q1 > 0 in order.
    pub(super) fn channels(&self) -> Vec<(f32, f32, f32)> {
        (0..self.q1.len())
            .filter(|&i| self.q1[i] > 0.0)
            .map(|i| (self.q1[i], self.q3[i], self.dwell_s[i]))
            .collect()
    }
}

/// The functions of `bytes` (`open` refuses an empty file first); `None` when the size is no multiple of the record (a file cut inside a record).
pub(super) fn read(b: &[u8], limits: &Limits) -> Result<Option<Vec<Function>>> {
    if !b.len().is_multiple_of(RECORD) {
        return Ok(None);
    }
    let n = limits.ok_entries((b.len() / RECORD) as u64)?;
    Ok(Some(
        (0..n)
            .map(|i| {
                let r = &b[i * RECORD..(i + 1) * RECORD];
                let slot = |base: usize| -> Vec<f32> {
                    (0..SLOTS).map(|k| f32_at(r, base + 4 * k)).collect()
                };
                Function {
                    indice: i as u32 + 1,
                    kind: r[0],
                    below: r[1],
                    cycle_s: f32_at(r, 2),
                    tof_depth: u16_at(r, 0x10),
                    q1: slot(0xA0),
                    q3: slot(0x120),
                    dwell_s: slot(0x20),
                }
            })
            .collect(),
    ))
}
