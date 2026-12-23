//! The file writer: header and file info first, then the controllers one after the other (an MS run, analog channels), then the file info with the
//! controller addresses and the head checksum. Written as a stream: memory grows with the scan count, not with the packet bytes.
use crate::bytes::{pascal, put_f64, put_u16, put_u32, put_u64};
use crate::checksum::{seal_stream, Checksum};
use crate::head::{file_info, header, HEADER_LEN};
use std::io::{BufWriter, Cursor, Read, Seek, SeekFrom, Write};

/// The instrument strings after a run header.
#[derive(Clone, Copy, Debug)]
pub enum Instrument<'a> {
    /// Model, name, serial number, software and hardware versions.
    Ms([&'a str; 5]),
    /// Three zero words, then name, maker, model, serial number, four empty strings and the label of the values (name and unit).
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

    fn bytes(&self) -> Vec<u8> {
        let (mut b, strings): (Vec<u8>, &[&str]) = match self {
            Instrument::Ms(s) => (Vec::new(), s),
            Instrument::Analog(s) => (vec![0u8; 12], s),
        };
        for s in strings {
            b.extend(pascal(s));
        }
        b
    }
}

/// What the index entry of a scan says.
#[derive(Clone, Copy, Debug)]
pub struct IndexRow {
    pub rt: f64,
    pub tic: f64,
    pub base_intensity: f64,
    pub base_mz: f64,
    pub low: f64,
    pub high: f64,
    /// The scan event number in the cycle (1 = the first).
    pub event_number: u16,
    /// An offset other than the packet's (a damaged entry, as [`crate::PAST_THE_END`]).
    pub index_offset: Option<u64>,
}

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

/// A diode-array controller: one spectrum per instant, `rows` in counts (`COUNTS_PER_AU` per absorbance unit) over `nm` (first, last, step).
pub struct Pda<'a> {
    pub times: &'a [f64],
    pub nm: (f64, f64, f64),
    pub rows: &'a [Vec<i32>],
}

/// The counts per absorbance unit the instruments write.
pub const COUNTS_PER_AU: f64 = 1e6;

/// The device words of the file info.
const DEVICE_PDA: u32 = 3;
const DEVICE_UV: u32 = 4;
const DEVICE_OTHER: u32 = 5;

/// The writer of one file.
pub struct RawWriter<W: Write + Seek> {
    w: BufWriter<W>,
    pos: u64,
    version: u32,
    controllers: Vec<u64>,
    /// The device word of the optical controllers, by run-header address (the others say 0).
    devices: Vec<(u64, u32)>,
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
            devices: Vec::new(),
            first_data: None,
        };
        me.put(&header(version, tag))?;
        me.put(&file_info(version, 0, &[], &[]))?;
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
    pub fn controllers(&self) -> &[u64] {
        &self.controllers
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
        }
    }

    /// Writes an analog controller; its run-header address.
    pub fn analog(&mut self, a: &Analog<'_>) -> std::io::Result<u64> {
        let data = self.pos;
        let mut b = Vec::new();
        for &(t, y) in a.points {
            put_f64(&mut b, y);
            if a.with_times {
                put_f64(&mut b, t);
            }
        }
        self.put(&b)?;
        let rh = self.pos;
        let t0 = a.points.first().map_or(0.0, |p| p.0);
        let t1 = a.points.last().map_or(0.0, |p| p.0);
        self.put(&run_header(
            a.points.len() as u32,
            0,
            a.mass,
            (t0, t1),
            [0, data, 0, 0, 0, 0, rh],
        ))?;
        self.put(&a.instrument.bytes())?;
        self.controllers.push(rh);
        Ok(rh)
    }

    /// Writes a diode-array controller; its run-header address.
    pub fn pda(&mut self, p: &Pda<'_>) -> std::io::Result<u64> {
        let (lo, hi, step) = p.nm;
        let (mut data, mut index) = (Vec::new(), Vec::new());
        for (k, (&t, row)) in p.times.iter().zip(p.rows).enumerate() {
            let start = data.len() as u64;
            for v in row {
                data.extend(v.to_le_bytes());
            }
            index.push(OpticalRow {
                number: k as u32 + 1,
                kind: 10,
                channels: 1,
                t,
                nm: (lo, hi),
                total: row.iter().map(|&v| f64::from(v)).sum(),
                offset: data.len() as u64,
            });
            for x in [1, lo as u32, hi as u32, 0] {
                put_u32(&mut data, x);
            }
            for x in [lo, hi, step, lo, 0.0, COUNTS_PER_AU] {
                put_f64(&mut data, x);
            }
            put_u32(&mut data, row.len() as u32);
            put_u32(&mut data, 0);
            put_u64(&mut data, start);
        }
        let device = Instrument::Analog([
            "",
            "Dionex",
            "Master Device",
            "",
            "",
            "",
            "",
            "Wavelength",
            "",
        ]);
        self.optical(&data, &index, DEVICE_PDA, &device)
    }

    /// Writes a UV detector that puts several channels in one sample: `points` are a time and one value (millionths of an absorbance unit) per channel.
    pub fn uv_channels(&mut self, points: &[(f64, Vec<f64>)]) -> std::io::Result<u64> {
        let (mut data, mut index) = (Vec::new(), Vec::new());
        for (k, (t, values)) in points.iter().enumerate() {
            index.push(OpticalRow {
                number: k as u32 + 1,
                kind: 12,
                channels: values.len() as u32,
                t: *t,
                nm: (520.0, 520.0),
                total: 0.0,
                offset: data.len() as u64,
            });
            for &v in values {
                put_f64(&mut data, v);
            }
        }
        let device = Instrument::Analog([
            "",
            "Thermo",
            "Accela PDA Detector",
            "",
            "",
            "",
            "",
            "Wavelength",
            "",
        ]);
        self.optical(&data, &index, DEVICE_UV, &device)
    }

    /// Writes a controller with a status log and no sample (a pump, an oven): the labels of its values, then one record per instant (minutes, values).
    pub fn device_log(
        &mut self,
        labels: &[&str],
        records: &[(f32, Vec<f32>)],
        messages: &[(f32, &str)],
    ) -> std::io::Result<u64> {
        let mut schema = Vec::new();
        put_u32(&mut schema, labels.len() as u32);
        for label in labels {
            put_u32(&mut schema, 0xA); // a 32-bit number
            put_u32(&mut schema, 0);
            schema.extend(pascal(label));
        }
        self.put(&schema)?;
        let mut log = Vec::new();
        for (t, values) in records {
            log.extend(t.to_le_bytes());
            log.extend(values.iter().flat_map(|v| v.to_le_bytes()));
        }
        let at = self.put(&log)?;
        let mut errors = 0u32.to_le_bytes().to_vec();
        for (t, message) in messages {
            errors.extend(t.to_le_bytes());
            errors.extend(pascal(message));
        }
        let errors_at = self.put(&errors)?;
        let rh = self.pos;
        let mut head = run_header(
            0,
            0,
            (0.0, 0.0),
            (0.0, 0.0),
            [0, 0, at, errors_at, 0, 0, rh],
        );
        // the counts of the two logs, one after the other
        for (k, n) in [records.len(), messages.len()].into_iter().enumerate() {
            let at = LOG_LENGTH + 4 * k;
            head[at..at + 4].copy_from_slice(&(n as u32).to_le_bytes());
        }
        self.put(&head)?;
        self.controllers.push(rh);
        self.devices.push((rh, DEVICE_OTHER));
        Ok(rh)
    }

    fn optical(
        &mut self,
        data: &[u8],
        rows: &[OpticalRow],
        device: u32,
        instrument: &Instrument<'_>,
    ) -> std::io::Result<u64> {
        let at = self.put(data)?;
        let rh = self.pos;
        let inst = instrument.bytes();
        let ends = |k: Option<&OpticalRow>| k.map_or(0.0, |r| r.t);
        let head = |index: u64| {
            let nm = rows.first().map_or((0.0, 0.0), |r| r.nm);
            let a = [index, at, 0, 0, 0, 0, rh];
            run_header(
                rows.len() as u32,
                0,
                nm,
                (ends(rows.first()), ends(rows.last())),
                a,
            )
        };
        let index = rh + (head(0).len() + inst.len()) as u64;
        self.put(&head(index))?;
        self.put(&inst)?;
        for r in rows {
            self.put(&r.bytes())?;
        }
        self.controllers.push(rh);
        self.devices.push((rh, device));
        Ok(rh)
    }

    /// Writes the file info, listing `listed` (default: the controllers in file order), and stores the head checksum.
    pub fn finish(self, listed: Option<&[u64]>, sum: Checksum) -> std::io::Result<W> {
        let mut w = self
            .w
            .into_inner()
            .map_err(std::io::IntoInnerError::into_error)?;
        let info = file_info(
            self.version,
            self.first_data.unwrap_or(0),
            listed.unwrap_or(&self.controllers),
            &self.devices,
        );
        w.seek(SeekFrom::Start(HEADER_LEN as u64))?;
        w.write_all(&info)?;
        seal_stream(&mut w, sum)?;
        Ok(w)
    }
}

/// A row of the index of an optical controller (versions 64 and 66: 72 bytes).
struct OpticalRow {
    number: u32,
    kind: u32,
    channels: u32,
    t: f64,
    nm: (f64, f64),
    total: f64,
    offset: u64,
}

impl OpticalRow {
    fn bytes(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(72);
        for x in [0, self.number, self.kind, self.channels, 1, 1] {
            put_u32(&mut b, x);
        }
        for x in [1.0, self.t, self.nm.0, self.nm.1, self.total] {
            put_f64(&mut b, x);
        }
        put_u64(&mut b, self.offset);
        b
    }
}

/// An MS run being written.
pub struct MsWriter<'a, W: Write + Seek> {
    f: &'a mut RawWriter<W>,
    data: u64,
    size: u64,
    rows: Vec<(u64, u32, IndexRow)>,
}

impl<W: Read + Write + Seek> MsWriter<'_, W> {
    /// Writes the packet of the next scan.
    pub fn scan(&mut self, packet: &[u8], row: IndexRow) -> std::io::Result<()> {
        self.f.put(packet)?;
        self.rows.push((self.size, packet.len() as u32, row));
        self.size += packet.len() as u64;
        Ok(())
    }

    /// Bytes of packets written so far.
    pub fn data_bytes(&self) -> u64 {
        self.size
    }

    /// Writes the logs, the trailer schema, the index, the run header, the scan events (`event(k)`) and the trailer records (`trailer(k)`); the
    /// run-header address.
    pub fn finish(
        self,
        tail: &MsTail<'_>,
        mut event: impl FnMut(usize) -> Vec<u8>,
        mut trailer: impl FnMut(usize) -> Vec<u8>,
    ) -> std::io::Result<u64> {
        let MsWriter { f, data, rows, .. } = self;
        let n = rows.len() as u32;
        let inst_log = f.put(&0u32.to_le_bytes())?;
        let mut schema = Vec::new();
        put_u32(&mut schema, tail.schema.len() as u32);
        for (t, label) in tail.schema {
            put_u32(&mut schema, *t);
            put_u32(&mut schema, 0);
            schema.extend(pascal(label));
        }
        let error_log = f.put(&schema)?;
        let index = f.pos;
        for (i, (off, len, r)) in rows.iter().enumerate() {
            f.put(&index_entry(f.version, i as u32, *off, *len, r))?;
        }
        let rh = f.pos;
        let mut events = 0u32.to_le_bytes().to_vec();
        for k in 0..rows.len() {
            events.extend(event(k));
        }
        let inst = tail.instrument.bytes();
        let head_len = run_header(n, n, tail.mass, tail.times, [0; 7]).len() as u64;
        let trailer_at = rh + head_len + inst.len() as u64;
        let params = trailer_at + events.len() as u64;
        f.put(&run_header(
            n,
            n,
            tail.mass,
            tail.times,
            [index, data, inst_log, error_log, trailer_at, params, rh],
        ))?;
        f.put(&inst)?;
        f.put(&events)?;
        for k in 0..rows.len() {
            f.put(&trailer(k))?;
        }
        f.controllers.push(rh);
        Ok(rh)
    }
}

/// An index entry: 88 bytes in version 66, 80 in 64.
fn index_entry(version: u32, i: u32, off: u64, len: u32, r: &IndexRow) -> Vec<u8> {
    let off = r.index_offset.unwrap_or(off);
    let mut b = Vec::with_capacity(88);
    put_u32(&mut b, off as u32);
    put_u32(&mut b, i);
    put_u16(&mut b, r.event_number);
    put_u16(&mut b, 0);
    put_u32(&mut b, i + 1);
    put_u32(&mut b, 0);
    put_u32(&mut b, len);
    for x in [r.rt, r.tic, r.base_intensity, r.base_mz, r.low, r.high] {
        put_f64(&mut b, x);
    }
    put_u64(&mut b, off);
    if version >= 66 {
        b.extend([0u8; 8]);
    }
    b
}

/// Where a run header says how many records its status log has.
const LOG_LENGTH: usize = 16;

/// A run header of versions 64 and 66: `scans` scans, `trailer` trailer records; addresses of the index, the data, the instrument log, the error log,
/// the scan events, the trailer records and the run header itself.
fn run_header(
    scans: u32,
    trailer: u32,
    mass: (f64, f64),
    times: (f64, f64),
    a: [u64; 7],
) -> Vec<u8> {
    let mut b = Vec::new();
    for x in [0, 0, u32::from(scans > 0), scans, 0, 0, 0, 0, 0, 0, 0, 0] {
        put_u32(&mut b, x);
    }
    for x in [1e9, mass.0, mass.1, times.0, times.1] {
        put_f64(&mut b, x);
    }
    b.extend(vec![0u8; 56 + 88 + 40 + 320]);
    for i in 0..13 {
        if i == 6 {
            b.extend([0u8; 16]);
        }
        b.extend(vec![0u8; 520]);
    }
    for x in [0, 0, trailer, 0, u32::from(trailer > 0), 0, 0, 0, 0, 0] {
        put_u32(&mut b, x);
    }
    for x in [a[0], a[1], a[2], a[3], 0, a[4], a[5], 0, a[6]] {
        put_u64(&mut b, x);
    }
    b.extend(vec![0u8; 96]);
    b
}
