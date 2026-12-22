//! The run header and the index entries of a controller, versions 57 to 66 (32-bit addresses before 64).
use crate::bytes::{put_f32, put_f64, put_u16, put_u32, put_u64};
use crate::head::Device;
use crate::writer::{IndexRow, NO_METHOD_EVENT};

/// The packet code of an index entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PacketKind {
    TrapCentroid = 18,
    TrapProfile = 19,
    FtCentroid = 20,
    FtProfile = 21,
    /// The flat records of a triple quadrupole before version 66.
    Flat = 24,
}

impl PacketKind {
    /// The code of a packet from its header: an FT packet has labels, resolutions or noise (or nothing at all, no peak list), a trap one none.
    pub fn of(packet: &[u8]) -> Self {
        let word = |i: usize| {
            let b = packet.get(4 * i..4 * i + 4);
            b.map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        };
        let ft = (4..7).any(|i| word(i) > 0) || word(2) == 0;
        match (ft, word(1) > 0) {
            (true, true) => Self::FtProfile,
            (true, false) => Self::FtCentroid,
            (false, true) => Self::TrapProfile,
            (false, false) => Self::TrapCentroid,
        }
    }
}

/// An index entry of an MS scan: 88 bytes in version 66, 80 in 64, 72 before. `(offset, length, kind)` of its packet.
pub(crate) fn index_entry(
    version: u32,
    i: u32,
    (off, len, kind): (u64, u32, PacketKind),
    r: &IndexRow,
) -> Vec<u8> {
    let off = r.index_offset.unwrap_or(off);
    let mut b = Vec::with_capacity(88);
    put_u32(&mut b, if version >= 64 { 0 } else { off as u32 });
    put_u32(&mut b, i);
    put_u16(&mut b, r.event_number);
    // the segment of the method: the first, or none
    let none = r.event_number == NO_METHOD_EVENT;
    put_u16(&mut b, if none { NO_METHOD_EVENT } else { 0 });
    put_u32(&mut b, i + 1);
    put_u32(&mut b, kind as u32);
    put_u32(&mut b, len);
    for x in [r.rt, r.tic, r.base_intensity, r.base_mz, r.low, r.high] {
        put_f64(&mut b, x);
    }
    if version >= 64 {
        put_u64(&mut b, off);
    }
    if version >= 66 {
        // the cycle, not counted
        put_u64(&mut b, 0);
    }
    b
}

/// An index entry of a channel value: 72 bytes from version 64 on, 64 before. The value stands in for the total.
pub(crate) fn signal_entry(
    version: u32,
    i: u32,
    off: u64,
    time: f64,
    value: f64,
    timed: bool,
) -> Vec<u8> {
    let mut b = Vec::with_capacity(72);
    put_u32(&mut b, if version >= 64 { 0 } else { off as u32 });
    put_u32(&mut b, i + 1);
    // packet code, packets, channels, evenly spaced or not
    for x in [if timed { 12 } else { 13 }, 1, 1, u32::from(!timed)] {
        put_u32(&mut b, x);
    }
    // rate, time, shortest and longest wavelength, total
    for x in [0.0, time, 0.0, 0.0, value] {
        put_f64(&mut b, x);
    }
    if version >= 64 {
        put_u64(&mut b, off);
    }
    b
}

/// What a run header says besides addresses.
pub(crate) struct RunFacts {
    pub scans: u32,
    /// Scan events, and as many trailer records.
    pub events: u32,
    /// Records of the status log.
    pub status: u32,
    pub mass: (f64, f64),
    pub times: (f64, f64),
    /// The kind of the controller and its place in the file.
    pub device: (Device, u32),
}

#[derive(Default)]
pub(crate) struct Addresses {
    pub index: u64,
    pub data: u64,
    pub status: u64,
    pub errors: u64,
    pub events: u64,
    pub trailer: u64,
    pub own: u64,
}

pub(crate) fn run_header(version: u32, f: &RunFacts, a: &Addresses) -> Vec<u8> {
    let wide = version >= 64;
    let old = |x: u64| if wide { 0 } else { x as u32 };
    let mut b = Vec::new();
    // revision, dataset, first and last scan, status records, errors, unused, the old addresses, the largest packet
    for x in [1, 0, 1, f.scans, f.status, 0, 0] {
        put_u32(&mut b, x);
    }
    for x in [a.index, a.data, a.status, a.errors, 0] {
        put_u32(&mut b, old(x));
    }
    for x in [1e9, f.mass.0, f.mass.1, f.times.0, f.times.1] {
        put_f64(&mut b, x);
    }
    // comments, then 13 temporary file names; after the sixth the mass resolution and the expected run time
    b.extend(vec![0u8; 56 + 88 + 40 + 320]);
    b.extend(vec![0u8; 6 * 520]);
    put_f64(&mut b, 0.5);
    put_f64(&mut b, f.times.1);
    b.extend(vec![0u8; 7 * 520]);
    let ms = f.device.0 == Device::Ms;
    let (kind, place) = (f.device.0 as u32, f.device.1);
    put_u32(&mut b, old(a.events));
    put_u32(&mut b, old(a.trailer));
    // scan events, trailer records, tune records
    for x in [f.events, f.events, u32::from(ms)] {
        put_u32(&mut b, x);
    }
    for x in if wide { [0, 0] } else { [kind, place] } {
        put_u32(&mut b, x);
    }
    put_u32(&mut b, old(a.own));
    // the unit of the mass tolerance, the decimals of a filter
    for x in [2, if ms { 4 } else { 2 }] {
        put_u32(&mut b, x);
    }
    if wide {
        for x in [a.index, a.data, a.status, a.errors, 0, a.events, a.trailer] {
            put_u64(&mut b, x);
        }
        put_u32(&mut b, kind);
        put_u32(&mut b, place);
        put_u64(&mut b, a.own);
        b.extend(vec![0u8; 96]);
    }
    b
}

/// The peaks of one scan of a triple quadrupole before version 66 (one peak per monitored product): m/z and intensity of each, a flag byte each, then
/// one segment record per peak and a closing one.
#[derive(Clone, Debug, Default)]
pub struct FlatPeaks(pub Vec<(f32, f32)>);

impl FlatPeaks {
    /// Bytes of the peaks and of their flags.
    pub fn peak_bytes(&self) -> u64 {
        9 * self.0.len() as u64
    }

    /// The segment records.
    pub fn segments(&self) -> u32 {
        self.0.len() as u32 + 1
    }

    pub fn bytes(&self, version: u32) -> Vec<u8> {
        let mut b = Vec::new();
        for &(mz, y) in &self.0 {
            put_f32(&mut b, mz);
            put_f32(&mut b, y);
        }
        b.resize(b.len() + self.0.len(), 0);
        let mut segment = |at: u32, low: f32, high: f32, tick: f64| {
            put_u32(&mut b, if version >= 64 { 0 } else { at });
            put_f32(&mut b, low);
            put_f32(&mut b, high);
            put_f64(&mut b, tick);
            if version >= 64 {
                put_u64(&mut b, at.into());
            }
        };
        for &(mz, _) in &self.0 {
            segment(0, mz - 0.002, mz + 0.002, 0.0002);
        }
        segment(8 * self.0.len() as u32, 0.0, 0.0, 0.0);
        b
    }
}
