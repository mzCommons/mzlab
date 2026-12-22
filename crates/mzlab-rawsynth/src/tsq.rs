//! A TSQ run of versions 57 to 63: one flat peak list per scan, no scan events, 32-bit addresses. Invented numbers; the cut, unverified-version and
//! unreadable-stream cases of the tests start from it. Analog controllers and stray controller addresses on request.
use crate::bytes::utf16;
use crate::checksum::{seal, Checksum};
use crate::head::header as file_header;

/// Where the scan data sits relative to the streams that describe it.
#[derive(Clone, Copy, PartialEq)]
pub enum Layout {
    /// header, data, scan index, run header (a cut in the data loses the index too).
    DataFirst,
    /// header, run header, scan index, data (a cut in the data leaves the index whole).
    DataLast,
}

pub struct Raw {
    /// Version of the layout written (57, 60, 62 or 63).
    pub layout_version: u32,
    /// Number written in the header (differs from `layout_version` for the unverified-version cases).
    pub declared_version: u32,
    pub scans: u32,
    pub peaks: u32,
    pub layout: Layout,
    /// Error-log entries declared in the run header, whatever the file holds.
    pub error_entries: u32,
    /// Entries written in the error log (minutes, text), after the run; `error_entries` is then their count.
    pub errors: Vec<(f32, String)>,
    /// Trailer record of each scan (ion injection time in ms, charge); empty: a file without a trailer.
    pub trailer: Vec<(f32, i32)>,
    /// Scan-event count written at the scan-trailer address.
    pub events: u32,
    /// Controllers after the MS one, appended after the run: `true` a sound analog channel (`Analog <k>`, unit `bar`, one value per scan), `false` a
    /// controller whose run-header address points past the end of the file.
    pub analog: Vec<bool>,
    /// A controller whose run-header address points past the end of the file, listed before the MS one.
    pub stray_first: bool,
    /// The scan whose index entry points past the end of the file (found when the file opens).
    pub entry_past_the_end: Option<u32>,
    /// The scan whose index entry declares more peaks than any record holds (found when its packet is decoded).
    pub entry_too_big: Option<u32>,
    /// What byte 148 stores.
    pub checksum: Checksum,
}

/// Type codes of the trailer schema.
const INT32: u32 = 0x8;
const FLOAT32: u32 = 0xA;

/// A run-header address past the end of every synthetic file.
pub const PAST_THE_END: u32 = 0x7fff_0000;

impl Raw {
    pub fn tsq(version: u32, scans: u32) -> Self {
        Self {
            layout_version: version,
            declared_version: version,
            scans,
            peaks: 3,
            layout: Layout::DataFirst,
            error_entries: 0,
            errors: Vec::new(),
            trailer: Vec::new(),
            events: 0,
            analog: Vec::new(),
            stray_first: false,
            entry_past_the_end: None,
            entry_too_big: None,
            checksum: Checksum::Right,
        }
    }

    pub fn bytes(&self) -> Vec<u8> {
        let records: Vec<Vec<u8>> = (0..self.scans).map(|k| record(self, k)).collect();
        let lens: Vec<u32> = records.iter().map(|r| r.len() as u32).collect();
        let index = index(self, &lens);
        let data: Vec<u8> = records.concat();
        let head = header(self);
        let mid_len = middle(self, 0, 0).len();
        let after_mid = (head.len() + mid_len) as u32;
        let rh_len = run_header(self, 0, 0, 0, 0).len() as u32;
        let schema = trailer_schema(self);
        let mut streams = schema.clone();
        streams.extend(u32s(&[self.events]));
        for &(ms, z) in &self.trailer {
            streams.extend(ms.to_le_bytes());
            streams.extend(z.to_le_bytes());
        }
        let after_index = streams.len() as u32;
        let (data_addr, rh_addr, index_addr) = addresses(
            self.layout,
            after_mid,
            data.len() as u32,
            index.len() as u32 + after_index,
            rh_len,
        );
        let trailer_addr = index_addr + (index.len() + schema.len()) as u32;
        let run_len = after_mid + data.len() as u32 + index.len() as u32 + after_index + rh_len;
        let (blocks, analog_addrs) = analog_blocks(self, run_len, rh_len);
        let mut addrs = vec![rh_addr];
        if self.stray_first {
            addrs.insert(0, PAST_THE_END);
        }
        addrs.extend(analog_addrs);
        let mut out = head;
        out.extend(middle_with(self, data_addr, &addrs));
        match self.layout {
            Layout::DataFirst => {
                out.extend(&data);
                out.extend(&index);
                out.extend(&streams);
                out.extend(run_header(
                    self,
                    rh_addr,
                    index_addr,
                    data_addr,
                    trailer_addr,
                ));
            }
            Layout::DataLast => {
                out.extend(run_header(
                    self,
                    rh_addr,
                    index_addr,
                    data_addr,
                    trailer_addr,
                ));
                out.extend(&index);
                out.extend(&streams);
                out.extend(&data);
            }
        }
        assert_eq!(out.len() as u32, run_len);
        if !schema.is_empty() {
            let at = trailer_addr - schema.len() as u32;
            out[rh_addr as usize + 40..rh_addr as usize + 44].copy_from_slice(&at.to_le_bytes());
        }
        out.extend(blocks);
        self.write_errors(&mut out, rh_addr as usize);
        seal(&mut out, self.checksum);
        out
    }
}

impl Raw {
    /// Appends the error log and writes its count and address in the run header at `rh`.
    fn write_errors(&self, out: &mut Vec<u8>, rh: usize) {
        if self.errors.is_empty() {
            return;
        }
        let (n, at) = (self.errors.len() as u32, out.len() as u32);
        out[rh + 20..rh + 24].copy_from_slice(&n.to_le_bytes());
        out[rh + 40..rh + 44].copy_from_slice(&at.to_le_bytes());
        out.extend(n.to_le_bytes());
        for (t, text) in &self.errors {
            out.extend(t.to_le_bytes());
            out.extend(u32s(&[text.encode_utf16().count() as u32]));
            out.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
        }
    }
}

/// The analog controllers of `r` written from byte `at`: per sound one its values, its run header (data before it, no trailer) and its InstID strings.
fn analog_blocks(r: &Raw, mut at: u32, rh_len: u32) -> (Vec<u8>, Vec<u32>) {
    let (mut out, mut addrs) = (Vec::new(), Vec::new());
    for (k, &sound) in r.analog.iter().enumerate() {
        if !sound {
            addrs.push(PAST_THE_END);
            continue;
        }
        let values: Vec<f64> = (0..r.scans)
            .map(|i| 100.0 + f64::from(i) + k as f64)
            .collect();
        let data_at = at;
        let rh_at = data_at + 8 * r.scans;
        let mut b = f64s(&values);
        b.extend(run_header(r, rh_at, 0, data_at, 0));
        b.extend(u32s(&[0, 0, 0]));
        let name = format!("Analog {k}");
        for i in 0..9 {
            let t = match i {
                0 => name.clone(),
                8 => format!("{name} bar"),
                _ => String::new(),
            };
            b.extend(u32s(&[t.encode_utf16().count() as u32]));
            b.extend(t.encode_utf16().flat_map(u16::to_le_bytes));
        }
        assert_eq!(rh_at - data_at + rh_len, 8 * r.scans + rh_len);
        at += b.len() as u32;
        addrs.push(rh_at);
        out.extend(b);
    }
    (out, addrs)
}

fn header(r: &Raw) -> Vec<u8> {
    file_header(r.declared_version, "tag")
}

/// SeqRow, ASInfo and RawFileInfo: only their size matters, so the strings are empty.
fn middle(r: &Raw, data_addr: u32, run_header_addr: u32) -> Vec<u8> {
    middle_with(r, data_addr, &[run_header_addr])
}

/// `middle` with the run-header address of every controller (the first two in their slots, the others in the area after them).
fn middle_with(r: &Raw, data_addr: u32, addrs: &[u32]) -> Vec<u8> {
    let v = r.layout_version;
    let mut b = u32s(&[0, 1, 0]);
    b.extend(utf16("1", 12));
    b.extend(f64s(&[0.0; 5]));
    let mut strings = 2 + 2 + 5 + 5; // unknown x2, id, comment, labels, methods, file name, path, vial
    if v >= 57 {
        strings += 2;
    }
    if v >= 60 {
        strings += 15;
    }
    b.extend(vec![0u8; strings * 4]);
    if v >= 57 {
        b.extend([0u8; 4]);
    }
    b.extend([0u8; 24 + 4]); // ASInfo preamble and empty string
    b.extend(u32s(&[0])); // RawFileInfo: method file present
    b.extend(u16s(&[2020, 1, 3, 1, 10, 0, 0, 0]));
    let at = |i: usize| addrs.get(i).copied().unwrap_or(0);
    let n = addrs.len().max(1) as u32;
    b.extend(u32s(&[0, data_addr, n, n, 0, 0, at(0), 0, 0, at(1)]));
    let mut area = vec![0u8; 8];
    for &a in addrs.iter().skip(2) {
        area.extend(u32s(&[a, 0, 0]));
    }
    area.resize(744, 0);
    b.extend(area);
    b.extend(vec![0u8; 6 * 4]);
    b
}

fn run_header(r: &Raw, at: u32, index_addr: u32, data_addr: u32, trailer_addr: u32) -> Vec<u8> {
    let mut b = u32s(&[0, 0, 1, r.scans, 0, r.error_entries, 0]);
    b.extend(u32s(&[index_addr, data_addr, index_addr, index_addr]));
    b.extend(u32s(&[0]));
    b.extend(f64s(&[1e6, 100.0, 900.0, 0.0, f64::from(r.scans) / 10.0]));
    b.extend(vec![0u8; 56 + 88 + 40 + 320]);
    assert_eq!(b.len(), 592);
    for i in 0..13 {
        if i == 6 {
            b.extend(f64s(&[0.0, 0.0]));
        }
        b.extend(vec![0u8; 520]);
    }
    // scan trailer address, scan params address, ntrailer, nparams, nsegs, unknown x2, own address, unknown x2
    b.extend(u32s(&[
        trailer_addr,
        trailer_addr + 4,
        0,
        0,
        1,
        0,
        0,
        at,
        0,
        0,
    ]));
    b
}

/// The schema of the trailer records, at the address of an error log without entries; nothing for a file without a trailer.
fn trailer_schema(r: &Raw) -> Vec<u8> {
    if r.trailer.is_empty() {
        return Vec::new();
    }
    let mut b = u32s(&[0, 2]);
    for (kind, label) in [
        (FLOAT32, "Ion Injection Time (ms):"),
        (INT32, "Charge State:"),
    ] {
        b.extend(u32s(&[kind, 0, label.encode_utf16().count() as u32]));
        b.extend(label.encode_utf16().flat_map(u16::to_le_bytes));
    }
    b
}

fn record(r: &Raw, k: u32) -> Vec<u8> {
    let mut b = Vec::new();
    for p in 0..r.peaks {
        b.extend((300.0f32 + 10.0 * p as f32 + k as f32).to_le_bytes());
        b.extend((1000.0f32 * (p + 1) as f32).to_le_bytes());
    }
    b.extend(vec![0u8; r.peaks as usize]);
    b
}

fn index(r: &Raw, data_len: &[u32]) -> Vec<u8> {
    let mut b = Vec::new();
    let mut end = 0u32;
    for (k, len) in data_len.iter().enumerate() {
        end += len;
        let at = |o: Option<u32>| o == Some(k as u32);
        let offset = if at(r.entry_past_the_end) {
            PAST_THE_END
        } else {
            end
        };
        let size = if at(r.entry_too_big) {
            0x00ff_ffff
        } else {
            r.peaks + 1
        };
        b.extend(u32s(&[offset, k as u32 + 1]));
        b.extend(u16s(&[1, 1]));
        b.extend(u32s(&[0, 0, size]));
        b.extend(f64s(&[
            0.1 * (k as f64 + 1.0),
            5000.0,
            3000.0,
            320.0,
            100.0,
            900.0,
        ]));
    }
    b
}

fn u16s(v: &[u16]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}
fn u32s(v: &[u32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}
fn f64s(v: &[f64]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}
/// Where the data, the run header and the scan index start for a layout, given the sizes of everything before them.
fn addresses(
    layout: Layout,
    after_mid: u32,
    data: u32,
    index: u32,
    rh_len: u32,
) -> (u32, u32, u32) {
    match layout {
        Layout::DataFirst => (after_mid, after_mid + data + index, after_mid + data),
        Layout::DataLast => {
            let ix = after_mid + rh_len;
            (ix + index, after_mid, ix)
        }
    }
}
