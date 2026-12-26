//! An LCQ file of format version 17, the oldest mzLab reads: a container without scan events or trailers, whose index rows of 288 bytes hold all of a scan.
//! The scans are those of `trap::lcq_file`. Invented numbers.
use crate::bytes::{pascal, put_f32, put_f64, put_u16, put_u32, utf16};
use crate::head::header;
use crate::set::SetFile;
use crate::trap::{fixed_peaks, product_scan, survey_scan, PRODUCTS, SURVEY};

/// The charge the zoom scans find, and the injection time of every scan.
pub const CHARGE: u8 = 2;
pub const INJECTION_MS: f32 = 12.5;

/// What the index row of a scan says.
struct Row {
    k: u32,
    /// Peaks in the record, or the 2 segment records of a profile.
    size: u32,
    offset: u32,
    base: (f32, u32),
    range: (f64, f64),
    /// The m/z the scan isolates: an MS2.
    precursor: Option<f32>,
}

impl Row {
    fn bytes(&self) -> Vec<u8> {
        let ms2 = self.precursor.is_some();
        let mut b = Vec::new();
        put_f64(&mut b, f64::from(self.base.1));
        put_f32(&mut b, self.range.0 as f32);
        put_f32(&mut b, self.range.1 as f32);
        put_u32(&mut b, self.k + 1);
        put_u32(&mut b, if ms2 { 3 } else { 5 });
        // 0.02 minutes a scan, in tenths of a millisecond
        put_u32(&mut b, 12_000 * (self.k + 1));
        put_u32(&mut b, 12_000 * (self.k + 1) + 5_000);
        put_u32(&mut b, self.base.1);
        put_f32(&mut b, self.base.0);
        put_f32(&mut b, INJECTION_MS);
        // a full MS2 that depends on the survey, or a zoom scan of the method; segment and event from 1
        b.extend(if ms2 { [12, 0, 1, 2] } else { [3, 1, 1, 1] });
        put_u32(&mut b, 0);
        put_u32(&mut b, if ms2 { 0x110 } else { 0x140 });
        put_u32(&mut b, if ms2 { 0x400 } else { 0 });
        b.resize(76, 0);
        b.extend(if ms2 { [0, 0, 1, 0] } else { [CHARGE, 1, 1, 0] });
        b.resize(84, 0);
        put_u32(&mut b, if ms2 { 2 } else { 1 });
        // the second place holds a value of another scan, as in instrument files
        for (at, value, old) in [
            (88, self.precursor.unwrap_or(0.0), 259.5),
            (128, 35.0, 15.0),
            (168, 0.25, 0.25),
            (208, 3.0, 2.5),
        ] {
            b.resize(at, 0);
            put_f32(&mut b, value);
            put_f32(&mut b, old);
        }
        b.resize(280, 0);
        put_u32(&mut b, self.offset);
        put_u32(&mut b, self.size);
        b
    }
}

/// The data of six scans, and their index rows.
fn scans() -> (Vec<u8>, Vec<u8>) {
    let (mut data, mut rows) = (Vec::new(), Vec::new());
    for k in 0..6 {
        let top = 1000 * (k / 2 + 1);
        let start = data.len() as u32;
        let row = if k % 2 == 0 {
            let p = survey_scan(top);
            data.extend(p.bytes(start));
            Row {
                k,
                size: 2,
                offset: start + p.point_bytes(),
                base: (152.5, top),
                range: SURVEY,
                precursor: None,
            }
        } else {
            let peaks = product_scan(top);
            data.extend(fixed_peaks(&peaks));
            Row {
                k,
                size: peaks.len() as u32,
                offset: start,
                base: (201.5, 300 + top),
                range: PRODUCTS,
                precursor: Some(152.5),
            }
        };
        rows.extend(row.bytes());
    }
    (data, rows)
}

/// The summary of the run, with the places of the streams.
fn summary(addresses: [u32; 4]) -> Vec<u8> {
    let mut b = Vec::new();
    for x in [0, 0, 1, 6, 0, 0, 0].into_iter().chain(addresses) {
        put_u32(&mut b, x);
    }
    put_u32(&mut b, 0);
    for x in [3300.0, 100.0, 400.0, 0.02, 0.12] {
        put_f64(&mut b, x);
    }
    b.resize(592, 0);
    b
}

/// The sequence row, the date and the labels.
fn sequence() -> Vec<u8> {
    let mut b = Vec::new();
    for x in [0, 1, 0] {
        put_u32(&mut b, x);
    }
    b.extend(utf16("1", 12));
    b.extend([0u8; 40]);
    b.extend([0u8; 4]);
    b.extend(pascal("synthetic"));
    // the other texts of the row, all empty
    b.extend([0u8; 4 * 11]);
    put_u32(&mut b, 1);
    for x in [2026u16, 1, 4, 1, 10, 0, 0, 0] {
        put_u16(&mut b, x);
    }
    for label in ["Study", "Client", "Laboratory", "Company", "Phone", "LCQ"] {
        b.extend(pascal(label));
    }
    b
}

/// Three cycles of a profile zoom survey and a centroid MS2.
pub(crate) fn lcq_first_file() -> SetFile {
    let (data, rows) = scans();
    let mut b = header(17, "synthetic");
    // that program left the checksum empty
    b[crate::checksum::AT..crate::checksum::AT + 4].fill(0);
    let names: Vec<u8> = ["run.raw", "a.tmp", "b.tmp", "c.tmp"]
        .iter()
        .flat_map(|n| pascal(n))
        .collect();
    let rest = [names, sequence()].concat();
    let data_at = (b.len() + 592 + rest.len()) as u32;
    let index_at = data_at + data.len() as u32;
    let end = index_at + rows.len() as u32;
    b.extend(summary([index_at, data_at, end, end]));
    b.extend(rest);
    b.extend(data);
    b.extend(rows);
    b.extend([0u8; 24]);
    SetFile {
        name: "lcq_v17.raw",
        what: "LCQ version 17: every scan described by its index row alone",
        levels: [1, 2].repeat(3),
        bytes: b,
    }
}
