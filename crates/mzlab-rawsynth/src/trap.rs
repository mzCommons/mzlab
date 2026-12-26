//! The scan records of an LCQ ion trap, which have no packet header: a profile on even steps of m/z and a list of fixed-point peaks. Invented numbers.
use crate::bytes::{put_f32, put_f64, put_u16, put_u32};
use crate::checksum::Checksum;
use crate::event::Event;
use crate::index::PacketKind;
use crate::logs::logs;
use crate::set::SetFile;
use crate::writer::{IndexRow, Instrument, MsTail, MsWriter, RawWriter, NO_METHOD_EVENT};
use std::io::{Read, Seek, Write};

/// A profile scan: point `i` is at `first + i * step`.
#[derive(Clone, Debug)]
pub struct StepProfile {
    pub first: f32,
    pub last: f32,
    pub step: f64,
    pub points: Vec<u32>,
}

impl StepProfile {
    /// Bytes before the segment records: a zero, then the points.
    pub(crate) fn point_bytes(&self) -> u32 {
        4 * self.points.len() as u32 + 4
    }

    /// The scan at byte `start` of the data: its points, the segment record (where they start) and the closing one (their bytes). The top
    /// bit of a point says it was measured: a vendor library leaves out one without it.
    pub(crate) fn bytes(&self, start: u32) -> Vec<u8> {
        let mut b = Vec::new();
        put_u32(&mut b, 0);
        for &y in &self.points {
            put_u32(&mut b, 0x8000_0000 | y);
        }
        put_u32(&mut b, start);
        put_f32(&mut b, self.first);
        put_f32(&mut b, self.last);
        put_f64(&mut b, self.step);
        put_u32(&mut b, self.point_bytes());
        b.extend([0xff; 16]);
        b
    }
}

/// The bytes of a list of peaks: the intensity in the upper three bytes of a word, the m/z as an integer and a fraction in 1/65536.
pub(crate) fn fixed_peaks(peaks: &[(f64, u32)]) -> Vec<u8> {
    let mut b = Vec::new();
    for &(mz, y) in peaks {
        put_u32(&mut b, y << 8);
        put_u16(&mut b, mz as u16);
        put_u16(&mut b, (mz.fract() * 65536.0) as u16);
    }
    b
}

impl<W: Read + Write + Seek> MsWriter<'_, W> {
    /// Writes the profile of the next scan of an LCQ. Its index entry points at the segment records, which come after the points, and counts them.
    pub fn step_scan(&mut self, p: &StepProfile, row: IndexRow) -> std::io::Result<()> {
        let bytes = p.bytes(self.data_bytes() as u32);
        let before = u64::from(p.point_bytes());
        self.record(&bytes, (before, 2, PacketKind::Steps), row)
    }

    /// Writes the peaks `(m/z, intensity)` of the next scan of an LCQ. Its index entry counts them.
    pub fn fixed_scan(&mut self, peaks: &[(f64, u32)], row: IndexRow) -> std::io::Result<()> {
        let count = peaks.len() as u32;
        self.record(&fixed_peaks(peaks), (0, count, PacketKind::Fixed), row)
    }
}

fn row(k: usize, peak: (f64, u32), (low, high): (f64, f64)) -> IndexRow {
    IndexRow {
        rt: 0.02 * (k + 1) as f64,
        tic: f64::from(peak.1),
        base_intensity: f64::from(peak.1),
        base_mz: peak.0,
        low,
        high,
        event_number: NO_METHOD_EVENT,
        index_offset: None,
    }
}

/// The m/z range of the surveys and of the product scans of the LCQ files.
pub(crate) const SURVEY: (f64, f64) = (150.0, 160.0);
pub(crate) const PRODUCTS: (f64, f64) = (100.0, 400.0);

/// A profile survey with one peak at 152.5, `top` high.
pub(crate) fn survey_scan(top: u32) -> StepProfile {
    StepProfile {
        first: SURVEY.0 as f32,
        last: SURVEY.1 as f32,
        step: 0.0625,
        points: (0..161)
            .map(|i: i32| top.saturating_sub(300 * i.abs_diff(40)))
            .collect(),
    }
}

/// The products of a survey peak `top` high.
pub(crate) fn product_scan(top: u32) -> [(f64, u32); 3] {
    [(120.25, 40), (201.5, 300 + top), (350.125, 7)]
}

/// Three cycles of a profile survey and a centroid MS2, as `version` writes them.
pub(crate) fn lcq_file(version: u32) -> SetFile {
    let mut f = RawWriter::memory(version, "synthetic");
    let mut ms = f.ms();
    logs(&mut ms);
    let (survey, ms2) = (SURVEY, PRODUCTS);
    for k in 0..3 {
        let top = 1000 * (k as u32 + 1);
        ms.step_scan(&survey_scan(top), row(2 * k, (152.5, top), survey))
            .expect("memory");
        ms.fixed_scan(&product_scan(top), row(2 * k + 1, (201.5, 300 + top), ms2))
            .expect("memory");
    }
    let schema = [(8, "Micro Scan Count:".to_string())];
    let tail = MsTail {
        schema: &schema,
        instrument: Instrument::Ms(["LCQ", "LCQ Deca", "SN00004", "1.3", "1.0"]),
        times: (0.02, 0.12),
        mass: (100.0, 400.0),
    };
    let mut full = Event::itms_msn(&[], survey.0, survey.1);
    (full.dependent, full.activation, full.profile) = (false, 0, true);
    let dependent = Event::itms_msn(&[152.5], ms2.0, ms2.1);
    ms.finish(
        &tail,
        |k| [&full, &dependent][k % 2].before_v66(version),
        |_| 1u32.to_le_bytes().to_vec(),
    )
    .expect("memory");
    let (name, what) = if version == 47 {
        (
            "lcq_v47.raw",
            "LCQ version 47: as version 62, with shorter scan events",
        )
    } else {
        (
            "lcq_v62.raw",
            "LCQ version 62: profile surveys on even steps, fixed-point peaks in the MS2",
        )
    };
    // the versions before 50 have no checksum
    let sum = if version < 50 {
        Checksum::Stored(0)
    } else {
        Checksum::Right
    };
    SetFile {
        name,
        what,
        levels: [1, 2].repeat(3),
        bytes: f.bytes_with(None, sum),
    }
}
