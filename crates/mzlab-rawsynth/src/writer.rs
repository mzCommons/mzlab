//! The file writer: header and file info first, then the controllers one after the other (an MS run, analog channels), then the file info with the
//! controller addresses and the head checksum. Written as a stream: memory grows with the scan count, not with the packet bytes.
//! After its data a controller is one chain, each block starting where the one before ends, as in instrument files (`tools/raw_layout_check.py` walks it):
//! run header, instrument strings, status-log fields and records, error log, for an MS run also the method events, the trailer fields and the tune
//! fields and values, then the index, the scan events and the trailer records.
use crate::bytes::{pascal, put_u32};
use crate::channel::{analog_inputs, sample_blocks, uv_channels, Analog, Channel, Pda};
use crate::checksum::{seal_stream, Checksum};
use crate::head::{file_info, header, Controller, Device, HEADER_LEN};
use crate::index::{index_entry, run_header, Addresses, PacketKind, RunFacts};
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

    fn name(&self) -> &'a str {
        match self {
            Instrument::Ms(s) => s[0],
            Instrument::Analog(s) => s[0],
        }
    }

    /// Valid (1), the unit code, the count of channel labels, then the strings.
    pub(crate) fn bytes(&self) -> Vec<u8> {
        let (words, strings, empty): ([u32; 3], &[&str], usize) = match self {
            Instrument::Ms(s) => ([1, 0, 0], s, 3),
            Instrument::Analog(s) => ([1, unit_code(s[8]), 1], s, 0),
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

/// The decimals of an m/z in the filter strings of an instrument: 3 on a triple quadrupole, 2 on an LCQ, 4 on the others written here.
pub(crate) fn filter_decimals(name: &str) -> u32 {
    match name {
        n if n.starts_with("TSQ") => 3,
        n if n.starts_with("LCQ") => 2,
        _ => 4,
    }
}

/// The unit code of a channel from its label, as the instruments write it.
fn unit_code(label: &str) -> u32 {
    match label.rsplit(' ').next() {
        Some("mAU") => 2,
        Some("bar") => 3,
        Some("pA") => 5,
        _ => 8,
    }
}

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

impl MsTail<'_> {
    /// What the run header of `n` scans says, in the `place`th controller of the file.
    fn facts(&self, n: u32, status: u32, place: u32) -> RunFacts {
        RunFacts {
            scans: n,
            events: n,
            trailers: n,
            status,
            errors: 0,
            largest: 1e9,
            mass: self.mass,
            decimals: filter_decimals(self.instrument.name()),
            times: self.times,
            device: (Device::Ms, place),
        }
    }
}

/// The writer of one file.
pub struct RawWriter<W: Write + Seek> {
    w: BufWriter<W>,
    pos: u64,
    pub(crate) version: u32,
    pub(crate) controllers: Vec<Controller>,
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

    pub(crate) fn put(&mut self, b: &[u8]) -> std::io::Result<u64> {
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
        self.channel(&a.channel())
    }

    /// Writes a diode-array controller; its run-header address.
    pub fn pda(&mut self, p: &Pda<'_>) -> std::io::Result<u64> {
        assert!(self.version >= 64, "a diode array has 64-bit addresses");
        self.channel(&p.channel())
    }

    /// Writes a UV detector that puts several channels in one sample: `points` are a time and one value (millionths of an absorbance unit) per channel.
    pub fn uv_channels(&mut self, points: &[(f64, Vec<f64>)]) -> std::io::Result<u64> {
        self.channel(&uv_channels(points))
    }

    /// Writes the A/D converter of the mass spectrometer: `points` are a time and the volts of each input.
    pub fn analog_inputs(&mut self, points: &[(f64, Vec<f64>)]) -> std::io::Result<u64> {
        self.channel(&analog_inputs(points, None))
    }

    /// Writes a pump with the layout of [`Self::analog_inputs`], whose value axis has the title `axis` (`Pressure (bar)`).
    pub fn pump_inputs(
        &mut self,
        points: &[(f64, Vec<f64>)],
        axis: &'static str,
    ) -> std::io::Result<u64> {
        self.channel(&analog_inputs(points, Some(axis)))
    }

    /// Writes a nanoLC pump: each item of `rows` is the samples (time, value) of one index row, `label` the unit and the code that ends `name` (`psi Pc`).
    pub fn sample_blocks(
        &mut self,
        name: &str,
        label: &str,
        rows: &[Vec<(f64, f64)>],
    ) -> std::io::Result<u64> {
        self.channel(&sample_blocks(name, label, rows))
    }

    fn channel(&mut self, c: &Channel<'_>) -> std::io::Result<u64> {
        let place = self.controllers.len() as u32;
        let (bytes, rh) = c.chain(self.version, self.pos, place);
        self.put(&bytes)?;
        self.controllers.push((c.device, rh));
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
        errors: 0,
        largest: 0.0,
        mass: (0.0, 0.0),
        decimals: 4,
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
        let bytes = p.bytes(self.f.version, self.size);
        // the entry points at the segment records after the peaks and counts them
        self.record(
            &bytes,
            (p.peak_bytes(), p.segments(), PacketKind::Flat),
            row,
        )
    }

    /// Writes a record without a packet header; its index entry points `before` bytes after its start and says `size` and `kind`.
    pub(crate) fn record(
        &mut self,
        bytes: &[u8],
        (before, size, kind): (u64, u32, PacketKind),
        row: IndexRow,
    ) -> std::io::Result<()> {
        self.f.put(bytes)?;
        self.rows.push((self.size + before, size, kind, row));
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
        let facts = tail.facts(n, status.1, f.controllers.len() as u32);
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
