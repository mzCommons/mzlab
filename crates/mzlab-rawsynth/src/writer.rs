//! The file writer: header and file info first, then the controllers one after the other (an MS run, analog channels), then the file info with the
//! controller addresses and the head checksum. Written as a stream: memory grows with the scan count, not with the packet bytes.
//! After its data a controller is one chain, each block starting where the one before ends, as in instrument files (`tools/raw_layout_check.py` walks it):
//! run header, instrument strings, status-log fields and records, error log, for an MS run also the method events, the trailer fields and the tune
//! fields and values, then the index, the scan events and the trailer records.
use crate::bytes::{pascal, put_f64, put_u32};
use crate::checksum::{seal_stream, Checksum};
use crate::head::{file_info, header, Controller, Device, HEADER_LEN};
use crate::index::{index_entry, run_header, signal_entry, Addresses, PacketKind, RunFacts};
use std::io::{BufWriter, Cursor, Read, Seek, SeekFrom, Write};

/// The instrument strings after a run header.
#[derive(Clone, Copy, Debug)]
pub enum Instrument<'a> {
    /// Name, model, serial number, software and hardware versions; flags and axis labels are written empty.
    Ms([&'a str; 5]),
    /// The one channel label, then maker, model, serial number, four empty strings (versions, flags, x axis) and the y axis (name and unit).
    Analog([&'a str; 9]),
}

impl<'a> Instrument<'a> {
    /// An invented Orbitrap Exploris 480.
    pub const EXPLORIS: Instrument<'static> = Instrument::Ms([
        "Orbitrap Exploris 480",
        "Orbitrap Exploris 480",
        "SN00000",
        "4.0",
        "1.0",
    ]);

    /// An analog channel: `label` is its name and unit.
    pub fn analog(
        name: &'a str,
        maker: &'a str,
        model: &'a str,
        serial: &'a str,
        label: &'a str,
    ) -> Self {
        Instrument::Analog([name, maker, model, serial, "", "", "", "", label])
    }

    /// Valid (1), the unit code, the count of channel labels, then the strings.
    pub(crate) fn bytes(&self) -> Vec<u8> {
        let (words, strings, empty): ([u32; 3], &[&str], usize) = match self {
            Instrument::Ms(s) => ([1, 0, 0], s, 3),
            Instrument::Analog(s) => ([1, UNIT_OTHER, 1], s, 0),
        };
        let mut b = Vec::new();
        for x in words {
            put_u32(&mut b, x);
        }
        for s in strings {
            b.extend(pascal(s));
        }
        b.resize(b.len() + 4 * empty, 0);
        b
    }
}

/// The unit code of a channel that names its unit in its label.
const UNIT_OTHER: u32 = 8;

/// The event number of a scan in a run without method events (every run of [`MsWriter`]), as instrument files write it.
pub const NO_METHOD_EVENT: u16 = u16::MAX;

/// What the index entry of a scan says.
#[derive(Clone, Copy, Debug)]
pub struct IndexRow {
    pub rt: f64,
    pub tic: f64,
    pub base_intensity: f64,
    pub base_mz: f64,
    pub low: f64,
    pub high: f64,
    /// The scan event number in the cycle, or [`NO_METHOD_EVENT`].
    pub event_number: u16,
    /// An offset other than the packet's (a damaged entry, as [`crate::PAST_THE_END`]).
    pub index_offset: Option<u64>,
}

/// The fields of a log: (type, decimals or length, label).
pub type Fields<'a> = &'a [(u32, u32, &'a str)];

/// The end of an MS run: the trailer schema, the instrument, the time and mass ranges of the run header.
pub struct MsTail<'a> {
    /// (type, label) of every trailer field.
    pub schema: &'a [(u32, String)],
    pub instrument: Instrument<'a>,
    pub times: (f64, f64),
    pub mass: (f64, f64),
}

/// An analog controller: one value per point, with its time when `with_times` (16 bytes a point), else 8 bytes a point.
pub struct Analog<'a> {
    pub points: &'a [(f64, f64)],
    pub with_times: bool,
    pub instrument: Instrument<'a>,
    pub mass: (f64, f64),
}

impl Analog<'_> {
    pub(crate) fn device(&self) -> Device {
        if self.with_times {
            Device::Uv
        } else {
            Device::Analog
        }
    }

    /// The whole controller, `place`th of the file, from byte `data`: values, run header, strings, empty logs, index; and the run-header address.
    pub(crate) fn chain(&self, version: u32, data: u64, place: u32) -> (Vec<u8>, u64) {
        let mut b = Vec::new();
        for &(t, y) in self.points {
            put_f64(&mut b, y);
            if self.with_times {
                put_f64(&mut b, t);
            }
        }
        let rh = data + b.len() as u64;
        let inst = self.instrument.bytes();
        let log = rh + run_header_len(version) + inst.len() as u64 + 4;
        let facts = RunFacts {
            scans: self.points.len() as u32,
            events: 0,
            trailers: 0,
            status: 0,
            mass: self.mass,
            times: (
                self.points.first().map_or(0.0, |p| p.0),
                self.points.last().map_or(0.0, |p| p.0),
            ),
            device: (self.device(), place),
        };
        let at = Addresses {
            index: log + 4,
            data,
            status: log,
            errors: log,
            own: rh,
            ..Addresses::default()
        };
        b.extend(run_header(version, &facts, &at));
        b.extend(inst);
        // no status fields, no errors
        b.extend([0u8; 8]);
        let step = if self.with_times { 16 } else { 8 };
        for (i, &(t, y)) in self.points.iter().enumerate() {
            let off = i as u64 * step;
            b.extend(signal_entry(version, i as u32, off, t, y, self.with_times));
        }
        (b, rh)
    }
}

/// The writer of one file.
pub struct RawWriter<W: Write + Seek> {
    w: BufWriter<W>,
    pos: u64,
    version: u32,
    controllers: Vec<Controller>,
    first_data: Option<u64>,
}

impl RawWriter<Cursor<Vec<u8>>> {
    /// A file in memory.
    pub fn memory(version: u32, tag: &str) -> Self {
        Self::new(Cursor::new(Vec::new()), version, tag).expect("memory")
    }

    /// The bytes of a file in memory.
    pub fn bytes_with(self, listed: Option<&[u64]>, sum: Checksum) -> Vec<u8> {
        self.finish(listed, sum).expect("memory").into_inner()
    }
}

impl<W: Read + Write + Seek> RawWriter<W> {
    /// Writes the header and a file info without addresses (`finish` fills them).
    pub fn new(w: W, version: u32, tag: &str) -> std::io::Result<Self> {
        let mut me = Self {
            w: BufWriter::with_capacity(1 << 20, w),
            pos: 0,
            version,
            controllers: Vec::new(),
            first_data: None,
        };
        me.put(&header(version, tag))?;
        me.put(&file_info(version, 0, &[]))?;
        Ok(me)
    }

    fn put(&mut self, b: &[u8]) -> std::io::Result<u64> {
        let at = self.pos;
        self.w.write_all(b)?;
        self.pos += b.len() as u64;
        Ok(at)
    }

    /// Where the next byte goes.
    pub fn position(&self) -> u64 {
        self.pos
    }

    /// Bytes of any kind at the end (a block a damaged address points to); their address.
    pub fn bytes(&mut self, b: &[u8]) -> std::io::Result<u64> {
        self.put(b)
    }

    /// The run-header addresses of the controllers written so far, in file order.
    pub fn controllers(&self) -> Vec<u64> {
        self.controllers.iter().map(|c| c.1).collect()
    }

    /// Starts an MS run here.
    pub fn ms(&mut self) -> MsWriter<'_, W> {
        let data = self.pos;
        self.first_data.get_or_insert(data);
        MsWriter {
            f: self,
            data,
            size: 0,
            rows: Vec::new(),
            status: (Vec::new(), 0, Vec::new()),
            tune: (Vec::new(), Vec::new()),
        }
    }

    /// Writes an analog controller; its run-header address.
    pub fn analog(&mut self, a: &Analog<'_>) -> std::io::Result<u64> {
        let device = a.device();
        let place = self.controllers.len() as u32;
        let (bytes, rh) = a.chain(self.version, self.pos, place);
        self.put(&bytes)?;
        self.controllers.push((device, rh));
        Ok(rh)
    }

    /// Writes the file info, listing `listed` (default: the controllers in file order), and stores the head checksum.
    /// An address of `listed` that is no controller of the file (a damaged table) is listed as a UV channel.
    pub fn finish(mut self, listed: Option<&[u64]>, sum: Checksum) -> std::io::Result<W> {
        // instrument files end with an empty word
        self.put(&[0u8; 4])?;
        let known = self.controllers;
        let list = listed.map_or_else(
            || known.clone(),
            |l| {
                l.iter()
                    .map(|&a| {
                        let c = known.iter().find(|c| c.1 == a);
                        c.copied().unwrap_or((Device::Uv, a))
                    })
                    .collect()
            },
        );
        let mut w = self
            .w
            .into_inner()
            .map_err(std::io::IntoInnerError::into_error)?;
        let info = file_info(self.version, self.first_data.unwrap_or(0), &list);
        w.seek(SeekFrom::Start(HEADER_LEN as u64))?;
        w.write_all(&info)?;
        seal_stream(&mut w, sum)?;
        Ok(w)
    }
}

/// An MS run being written.
pub struct MsWriter<'a, W: Write + Seek> {
    f: &'a mut RawWriter<W>,
    data: u64,
    size: u64,
    rows: Vec<(u64, u32, PacketKind, IndexRow)>,
    /// Field block, record count, records.
    status: (Vec<u8>, u32, Vec<u8>),
    tune: (Vec<u8>, Vec<u8>),
}

/// The field block of a log: the count, then type, decimals or length and label of each.
pub(crate) fn field_block<'a>(
    fields: impl ExactSizeIterator<Item = (u32, u32, &'a str)>,
) -> Vec<u8> {
    let mut b = Vec::new();
    put_u32(&mut b, fields.len() as u32);
    for (kind, size, label) in fields {
        put_u32(&mut b, kind);
        put_u32(&mut b, size);
        b.extend(pascal(label));
    }
    b
}

pub(crate) fn run_header_len(version: u32) -> u64 {
    let none = RunFacts {
        scans: 0,
        events: 0,
        trailers: 0,
        status: 0,
        mass: (0.0, 0.0),
        times: (0.0, 0.0),
        device: (Device::Ms, 0),
    };
    run_header(version, &none, &Addresses::default()).len() as u64
}

impl<W: Read + Write + Seek> MsWriter<'_, W> {
    /// The status log: its fields and its records (each a time in minutes, `f32`, then the values).
    pub fn status(&mut self, fields: Fields<'_>, records: &[Vec<u8>]) {
        let block = field_block(fields.iter().copied());
        self.status = (block, records.len() as u32, records.concat());
    }

    /// The tune file: its fields and their values.
    pub fn tune(&mut self, fields: Fields<'_>, values: Vec<u8>) {
        self.tune = (field_block(fields.iter().copied()), values);
    }

    /// Writes the packet of the next scan.
    pub fn scan(&mut self, packet: &[u8], row: IndexRow) -> std::io::Result<()> {
        let kind = PacketKind::of(packet);
        self.f.put(packet)?;
        self.rows.push((self.size, packet.len() as u32, kind, row));
        self.size += packet.len() as u64;
        Ok(())
    }

    /// Writes the record of the next scan of a triple quadrupole before version 66 ([`crate::FlatPeaks`]).
    pub fn flat_scan(&mut self, p: &crate::FlatPeaks, row: IndexRow) -> std::io::Result<()> {
        let bytes = p.bytes(self.f.version);
        self.f.put(&bytes)?;
        // the entry points at the segment records after the peaks and counts them
        let segments = self.size + p.peak_bytes();
        self.rows
            .push((segments, p.segments(), PacketKind::Flat, row));
        self.size += bytes.len() as u64;
        Ok(())
    }

    /// Bytes of packets written so far.
    pub fn data_bytes(&self) -> u64 {
        self.size
    }

    /// Writes the run header and every block after it, with the scan events (`event(k)`) and the trailer records (`trailer(k)`); the run-header address.
    pub fn finish(
        self,
        tail: &MsTail<'_>,
        mut event: impl FnMut(usize) -> Vec<u8>,
        mut trailer: impl FnMut(usize) -> Vec<u8>,
    ) -> std::io::Result<u64> {
        let MsWriter {
            f,
            data,
            rows,
            mut status,
            mut tune,
            ..
        } = self;
        let n = rows.len() as u32;
        for block in [&mut status.0, &mut tune.0] {
            if block.is_empty() {
                put_u32(block, 0);
            }
        }
        let rh = f.pos;
        let inst = tail.instrument.bytes();
        let status_at = rh + run_header_len(f.version) + (inst.len() + status.0.len()) as u64;
        let errors = status_at + status.2.len() as u64;
        // no errors; no events of a method, as a tribrid writes it
        let mut before_index = vec![0u8; 8];
        before_index.extend(field_block(
            tail.schema.iter().map(|(t, label)| (*t, 0, label.as_str())),
        ));
        before_index.extend(tune.0);
        before_index.extend(tune.1);
        let index = errors + before_index.len() as u64;
        let entries: Vec<u8> = rows
            .iter()
            .enumerate()
            .flat_map(|(i, (off, len, kind, r))| {
                index_entry(f.version, i as u32, (*off, *len, *kind), r)
            })
            .collect();
        // the count of the events; version 66 leaves it empty
        let count = if f.version >= 66 { 0 } else { n };
        let mut events = count.to_le_bytes().to_vec();
        for k in 0..rows.len() {
            events.extend(event(k));
        }
        let events_at = index + entries.len() as u64;
        let facts = RunFacts {
            scans: n,
            events: n,
            trailers: n,
            status: status.1,
            mass: tail.mass,
            times: tail.times,
            device: (Device::Ms, f.controllers.len() as u32),
        };
        let at = Addresses {
            index,
            data,
            status: status_at,
            errors,
            events: events_at,
            trailer: events_at + events.len() as u64,
            own: rh,
        };
        f.put(&run_header(f.version, &facts, &at))?;
        for block in [
            &inst,
            &status.0,
            &status.2,
            &before_index,
            &entries,
            &events,
        ] {
            f.put(block)?;
        }
        debug_assert_eq!(f.pos, at.trailer);
        for k in 0..rows.len() {
            f.put(&trailer(k))?;
        }
        f.controllers.push((Device::Ms, rh));
        Ok(rh)
    }
}
