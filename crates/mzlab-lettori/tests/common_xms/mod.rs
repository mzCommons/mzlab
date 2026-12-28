//! A writer of `.xms` files with invented numbers (docs/agenti/varian-xms.md).
#![allow(dead_code)]

pub mod sms;

/// Where the parts of a file start: its directory takes the bytes before.
pub const MS_DATA: usize = 3238;
/// The bytes of the head of `MSData`, of a scan and of the part of a segment before its events.
pub const HEAD: usize = 0xA26;
pub const RECORD: usize = 282;
const EVENTS: usize = 199;
const EVENT: usize = 242;
/// 2020-01-02T03:04:05Z.
const START: u32 = 1_577_934_245;

/// An event of the method: the masses its two filters let through (0, 0 for one that is open), the collision energy and the polarity.
#[derive(Clone, Copy)]
pub struct Event {
    pub q1: (f64, f64),
    pub q3: (f64, f64),
    pub energy: f64,
    pub positive: bool,
}

const OPEN: (f64, f64) = (0.0, 0.0);

fn event(q1: (f64, f64), q3: (f64, f64), energy: f64) -> Event {
    Event {
        q1,
        q3,
        energy,
        positive: true,
    }
}

/// The window the instrument writes for one ion.
fn at(mz: f64) -> (f64, f64) {
    (mz - 0.35, mz + 0.35)
}

/// A transition of positive ions.
pub fn transition(q1: f64, q3: f64, energy: f64) -> Event {
    event(at(q1), at(q3), energy)
}

pub struct Run {
    /// Each segment: its events, and how many times they were measured in turn.
    pub segments: Vec<(Vec<Event>, usize)>,
    pub sample: &'static str,
    pub log: Vec<&'static str>,
}

const LC: [&str; 9] = [
    "Log",
    "MSWS 8.2.1 for TQ MS  Version 8.2.1",
    "EVOQ LC-TQ Elite",
    "Serial Number: INV0042",
    "*** Temperatures ***",
    "Manifold Temperature: 41.0 deg C",
    "*** File History ***",
    "JAN 02 2020   03:04:05 AM (rt: 0.08 min.)",
    "*** Tune Tables ***",
];

/// A scheduled run of transitions: the second segment keeps one of the first and adds a negative one, and the first lists one twice.
pub fn mrm() -> Run {
    let kept = transition(300.0, 150.2, 20.0);
    let negative = Event {
        positive: false,
        ..transition(410.5, 79.0, 35.0)
    };
    let twice = transition(222.0, 111.0, 12.0);
    let mut log = LC.to_vec();
    log.push("Tune table INVENTED_ESI_POS");
    Run {
        segments: vec![(vec![kept, twice, twice], 6), (vec![negative, kept], 5)],
        sample: "Mix 1",
        log,
    }
}

/// A run of an EI source with a full scan and one ion alone.
pub fn full() -> Run {
    let scan = event((40.0, 400.0), OPEN, 0.0);
    let ion = event(at(207.0), OPEN, 0.0);
    Run {
        segments: vec![(vec![scan, ion], 8)],
        sample: "",
        log: vec!["Log", "*** Ion source ***", "EI Filament used: 1"],
    }
}

/// One scan of every other kind: product, precursor, neutral loss, and a scan of the third filter.
pub fn kinds() -> Run {
    let events = vec![
        event(at(350.0), (50.0, 360.0), 25.0),
        event((100.0, 500.0), at(184.1), 30.0),
        event((100.0, 500.0), (82.0, 482.0), 15.0),
        event(OPEN, (60.0, 300.0), 0.0),
    ];
    Run {
        segments: vec![(events, 2)],
        sample: "kinds",
        log: LC.to_vec(),
    }
}

fn put(b: &mut [u8], at: usize, v: &[u8]) {
    b[at..at + v.len()].copy_from_slice(v);
}

fn wide(s: &str) -> Vec<u8> {
    s.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

/// The peaks of scan `n` of an event: one for a single ion, thirty for a range.
pub fn peaks(e: &Event, n: usize) -> Vec<(f64, f64)> {
    let range = [e.q3, e.q1].into_iter().find(|r| r.1 - r.0 > 2.0);
    let Some((lo, hi)) = range else {
        let mz = if e.q3 == OPEN { e.q1 } else { e.q3 };
        return vec![((mz.0 + mz.1) / 2.0, 100.0 + 10.5 * n as f64)];
    };
    let step = (hi - lo) / 30.0;
    let one = |i: usize| {
        (
            lo + step * (i as f64 + 0.5),
            f64::from((i * 7 % 30) as u32) + 1.0 + n as f64,
        )
    };
    (0..30).map(one).collect()
}

impl Run {
    fn segment(&self, k: usize, first: usize, scans: usize, size: usize) -> Vec<u8> {
        let events = &self.segments[k].0;
        let mut b = vec![0; size];
        put(&mut b, 0, &(k as u16 + 1).to_le_bytes());
        put(&mut b, 18, &[events.len() as u8]);
        put(&mut b, 19, &(first as u32).to_le_bytes());
        put(&mut b, 23, &((first + scans - 1) as u32).to_le_bytes());
        for (i, e) in events.iter().enumerate() {
            let from = EVENTS + EVENT * i;
            let b = &mut b[from..from + EVENT];
            let kind = if e.q3 == OPEN { 18u16 } else { 14 };
            let sign = if e.positive { -1.0 } else { 1.0 };
            put(b, 22, &(kind + u16::from(!e.positive)).to_le_bytes());
            put(b, 26, &wide("event"));
            put(b, 186, &(sign * e.energy).to_le_bytes());
            put(b, 210, &f64::from(u8::from(e.positive)).to_le_bytes());
        }
        b
    }

    /// Every scan in the order it was measured: its segment, its event and its turn.
    pub fn scans(&self) -> Vec<(usize, usize, usize)> {
        let of = |(k, s): (usize, &(Vec<Event>, usize))| {
            let n = s.0.len();
            (0..s.1).flat_map(move |t| (0..n).map(move |e| (k, e, t)))
        };
        self.segments.iter().enumerate().flat_map(of).collect()
    }

    /// The time (min) of scan `n` from 0.
    pub fn time(n: usize) -> f64 {
        0.5 + n as f64 * 0.01
    }

    pub fn bytes(&self) -> Vec<u8> {
        let most = self.segments.iter().map(|s| s.0.len()).max().unwrap_or(0);
        let size = EVENTS + EVENT * most;
        let (mut segments, mut records, mut data) = (Vec::new(), Vec::new(), Vec::new());
        let mut first = 1;
        for (k, s) in self.segments.iter().enumerate() {
            let n = s.0.len() * s.1;
            segments.extend(self.segment(k, first, n, size));
            first += n;
        }
        let scans = self.scans();
        for (n, &(k, i, turn)) in scans.iter().enumerate() {
            let e = &self.segments[k].0[i];
            let own = peaks(e, turn);
            let top = own
                .iter()
                .fold((0.0, 0.0), |a, p| if p.1 > a.1 { *p } else { a });
            let mut r = [0; RECORD];
            put(&mut r, 0, &(own.len() as u32 * 17).to_le_bytes());
            put(&mut r, 4, &(data.len() as u32).to_le_bytes());
            put(&mut r, 12, &(n as u32 + 1).to_le_bytes());
            let total: f64 = own.iter().map(|p| p.1).sum();
            let numbers = [Run::time(n), total, e.q1.1, e.q1.0, e.q3.1, e.q3.0];
            for (j, v) in numbers.iter().enumerate() {
                put(&mut r, 16 + 8 * j, &v.to_le_bytes());
            }
            put(&mut r, 80, &top.0.to_le_bytes());
            put(&mut r, 92, &(k as u16 + 1).to_le_bytes());
            put(&mut r, 94, &(i as u16).to_le_bytes());
            put(&mut r, 270, &top.1.to_le_bytes());
            records.extend(r);
            for (mz, y) in own {
                data.extend(mz.to_le_bytes());
                data.extend(y.to_le_bytes());
                data.push(0);
            }
        }
        let mut head = vec![0; HEAD];
        put(&mut head, 0x20, &START.to_le_bytes());
        put(&mut head, 0x24, &(START + 600).to_le_bytes());
        put(&mut head, 0x28, &(self.segments.len() as u16).to_le_bytes());
        put(&mut head, 0x2E, &(scans.len() as u32).to_le_bytes());
        put(&mut head, 0x39E, &wide(self.sample));
        let mut place = HEAD;
        for (i, part) in [&segments, &records, &data].iter().enumerate() {
            put(&mut head, 0xA0E + 8 * i, &(place as u64).to_le_bytes());
            place += part.len();
        }
        let mut log = Vec::new();
        for l in &self.log {
            let mut line = [0; 64];
            put(&mut line, 0, format!(">>{l}").as_bytes());
            log.extend(line);
        }
        let ms: Vec<u8> = [head, segments, records, data].concat();
        // the directory: where each part starts and ends, and its name
        let mut b = vec![0; MS_DATA];
        put(&mut b, 0, &[0x1c, 0, 0xb0, 4, 0x0a, 0]);
        let middle = MS_DATA + log.len();
        let parts = [
            ("LogFile", MS_DATA, middle),
            ("MSData", middle, middle + ms.len()),
        ];
        for (i, (name, from, to)) in parts.into_iter().enumerate() {
            let e = 38 + 50 * i;
            put(&mut b, e, &(from as u32).to_le_bytes());
            put(&mut b, e + 4, &(to as u32).to_le_bytes());
            put(&mut b, e + 8, &(i as u16).to_le_bytes());
            put(&mut b, e + 18, name.as_bytes());
        }
        [b, log, ms].concat()
    }
}
