//! A TSQ run of versions 57 to 63: one flat peak list per scan, no scan events, 32-bit addresses. Invented numbers; the cut, unverified-version and
//! unreadable-stream cases of the tests start from it. Analog controllers and stray controller addresses on request.
use crate::channel::Analog;
use crate::checksum::{seal, Checksum};
use crate::event::Event;
use crate::head::{file_info, header, Controller, Device};
use crate::index::{index_entry, run_header, Addresses, FlatPeaks, PacketKind, RunFacts};
use crate::writer::{
    field_block, filter_decimals, run_header_len, IndexRow, Instrument, NO_METHOD_EVENT,
};

/// Where the scan data sits relative to the streams that describe it.
#[derive(Clone, Copy, PartialEq)]
pub enum Layout {
    /// header, data, run header, scan index (a cut in the data loses the index too).
    DataFirst,
    /// header, run header, scan index, data (a cut in the data leaves the index whole).
    DataLast,
}

pub struct Raw {
    /// Version of the layout written (57, 60, 62 or 63).
    pub layout_version: u32,
    /// Number written in the header (differs from `layout_version` for the unverified-version cases).
    pub declared_version: u32,
    /// The model in the instrument strings; empty = no strings but empty ones.
    pub model: String,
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

/// A run-header address past the end of every synthetic file.
pub const PAST_THE_END: u32 = 0x7fff_0000;

impl Raw {
    pub fn tsq(version: u32, scans: u32) -> Self {
        Self {
            layout_version: version,
            declared_version: version,
            model: "TSQ Vantage".into(),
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

    /// Bytes of one scan: its peaks, their flags and its segment records.
    pub fn record_len(&self) -> usize {
        record(self, 0).bytes(self.layout_version, 0).len()
    }

    /// Where the run header starts.
    pub fn run_header_at(&self) -> usize {
        let v = self.layout_version;
        let start = header(v, "").len() + file_info(v, 0, &[]).len();
        match self.layout {
            Layout::DataFirst => start + self.scans as usize * self.record_len(),
            Layout::DataLast => start,
        }
    }

    pub fn bytes(&self) -> Vec<u8> {
        let v = self.layout_version;
        let records: Vec<FlatPeaks> = (0..self.scans).map(|k| record(self, k)).collect();
        let mut data = Vec::new();
        for r in &records {
            let start = data.len() as u64;
            data.extend(r.bytes(v, start));
        }
        let index = index(self, &records);
        let tail = after_run_header(self);
        let start = (header(v, "").len() + file_info(v, 0, &[]).len()) as u64;
        let (data_len, index_len) = (data.len() as u64, index.len() as u64);
        let run_len = run_header_len(v) + tail.bytes.len() as u64;
        let (own, data_at) = match self.layout {
            Layout::DataFirst => (start + data_len, start),
            Layout::DataLast => (
                start,
                start + run_len + index_len + 4 + 8 * self.trailer.len() as u64,
            ),
        };
        let index_at = own + run_len;
        let at = Addresses {
            index: index_at,
            data: data_at,
            status: own + run_header_len(v) + tail.logs,
            errors: own + run_header_len(v) + tail.logs,
            events: index_at + index_len,
            trailer: index_at + index_len + 4,
            own,
        };
        let facts = RunFacts {
            scans: self.scans,
            events: 0,
            trailers: self.trailer.len() as u32,
            status: 0,
            errors: 0,
            largest: 1e9,
            mass: (100.0, 900.0),
            decimals: filter_decimals(&self.model),
            times: (0.0, f64::from(self.scans) / 10.0),
            device: (Device::Ms, u32::from(self.stray_first)),
        };
        let mut run = run_header(v, &facts, &at);
        run[20..24].copy_from_slice(&self.error_entries.to_le_bytes());
        run.extend(tail.bytes);
        run.extend(&index);
        run.extend(self.events.to_le_bytes());
        for &(ms, z) in &self.trailer {
            run.extend(ms.to_le_bytes());
            run.extend(z.to_le_bytes());
        }
        let run_end = start + run.len() as u64 + data_len;
        let mut listed: Vec<Controller> = vec![(Device::Ms, own)];
        if self.stray_first {
            listed.insert(0, (Device::Uv, PAST_THE_END.into()));
        }
        let blocks = self.analog_blocks(run_end, &mut listed);
        let mut out = header(self.declared_version, "tag");
        out.extend(file_info(v, data_at, &listed));
        match self.layout {
            Layout::DataFirst => {
                out.extend(&data);
                out.extend(&run);
            }
            Layout::DataLast => {
                out.extend(&run);
                out.extend(&data);
            }
        }
        out.extend(blocks);
        self.write_errors(&mut out, own as usize);
        seal(&mut out, self.checksum);
        out
    }

    /// The analog controllers from byte `at`, each added to `listed`.
    fn analog_blocks(&self, mut at: u64, listed: &mut Vec<Controller>) -> Vec<u8> {
        let mut out = Vec::new();
        for (k, &sound) in self.analog.iter().enumerate() {
            if !sound {
                listed.push((Device::Analog, PAST_THE_END.into()));
                continue;
            }
            let points: Vec<(f64, f64)> = (0..self.scans)
                .map(|i| (f64::from(i) / 10.0, 100.0 + f64::from(i) + k as f64))
                .collect();
            let (name, label) = (format!("Analog {k}"), format!("Analog {k} bar"));
            let a = Analog {
                points: &points,
                with_times: false,
                instrument: Instrument::analog(&name, "", "", "", &label),
                mass: (100.0, 900.0),
            };
            let (bytes, own) = a
                .channel()
                .chain(self.layout_version, at, listed.len() as u32);
            at += bytes.len() as u64;
            listed.push((Device::Analog, own));
            out.extend(bytes);
        }
        out
    }
}

/// The blocks between the run header and the index, and where in them the logs start.
struct Tail {
    bytes: Vec<u8>,
    logs: u64,
}

/// A triple quadrupole of this layout has the SRM event in its method; a single quadrupole has no SRM event to write.
fn has_method_event(model: &str) -> bool {
    model.starts_with("TSQ")
}

/// Strings, no status fields, no errors, one segment of one SRM event (the events of the method stand in for the missing scan events), the trailer fields
/// and no tune fields.
fn after_run_header(r: &Raw) -> Tail {
    let (version, model) = (r.layout_version, r.model.as_str());
    let mut bytes = Instrument::Ms([model, model, "SN63", "2.0", "1.0"]).bytes();
    bytes.extend([0u8; 4]);
    let logs = bytes.len() as u64;
    let srm = has_method_event(model);
    bytes.extend([0u8; 4]);
    bytes.extend(u32::from(srm).to_le_bytes());
    if srm {
        bytes.extend(1u32.to_le_bytes());
        bytes
            .extend(Event::srm(450.0, 20.0, &[(299.5, 300.5), (309.5, 310.5)]).quadrupole(version));
    }
    // 10 is a 32-bit real, 8 a 32-bit integer
    let schema = [(10, 2, "Ion Injection Time (ms):"), (8, 0, "Charge State:")];
    let fields = if r.trailer.is_empty() {
        &[]
    } else {
        &schema[..]
    };
    bytes.extend(field_block(fields.iter().copied()));
    bytes.extend([0u8; 4]);
    Tail { bytes, logs }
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
            out.extend(crate::bytes::pascal(text));
        }
    }
}

fn record(r: &Raw, k: u32) -> FlatPeaks {
    FlatPeaks(
        (0..r.peaks)
            .map(|p| (300.0 + 10.0 * p as f32 + k as f32, 1000.0 * (p + 1) as f32))
            .collect(),
    )
}

fn index(r: &Raw, records: &[FlatPeaks]) -> Vec<u8> {
    let (mut b, mut start) = (Vec::new(), 0u64);
    for (k, p) in records.iter().enumerate() {
        let at = |o: Option<u32>| o == Some(k as u32);
        let size = if at(r.entry_too_big) {
            0x00ff_ffff
        } else {
            p.segments()
        };
        let row = IndexRow {
            rt: 0.1 * (k as f64 + 1.0),
            tic: 5000.0,
            base_intensity: 3000.0,
            base_mz: 320.0,
            low: 100.0,
            high: 900.0,
            event_number: if has_method_event(&r.model) {
                0
            } else {
                NO_METHOD_EVENT
            },
            index_offset: at(r.entry_past_the_end).then_some(PAST_THE_END.into()),
        };
        let entry = (start + p.peak_bytes(), size, PacketKind::Flat);
        let mut e = index_entry(r.layout_version, k as u32, entry, &row);
        if r.trailer.is_empty() {
            // nothing of its own: the event of the method
            e[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
        }
        b.extend(e);
        start += p.bytes(r.layout_version, start).len() as u64;
    }
    b
}
