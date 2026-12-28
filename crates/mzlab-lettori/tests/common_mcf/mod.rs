//! A flexImaging run made in the test, with invented numbers: `Storage.mcf_idx` and the `.mcf` containers with their indexes (docs/agenti/bruker-flex.md).
#![allow(dead_code)]

pub mod icr;

use super::common_baf::golomb_as;
use super::common_sqlite::{db_rows, V};

/// The start of the names of the containers.
const RUN: &str = "0a1b2c3d-0000-4000-8000-00000000abcd";

/// A value of a blob.
#[derive(Clone)]
pub enum X {
    Null,
    I(i64),
    F(f64),
    T(String),
    Bytes(Vec<u8>),
    /// Real numbers, their type written once.
    Numbers(Vec<f64>),
    Object(Vec<(&'static str, X)>),
    /// Objects of one class.
    Array(Vec<X>),
    /// Values with their types.
    List(Vec<X>),
}

#[derive(Default)]
struct Writer {
    b: Vec<u8>,
    names: Vec<&'static str>,
}

impl Writer {
    /// The lowest seven bits first.
    fn n(&mut self, mut v: u32) {
        while v > 0x7F {
            self.b.push(v as u8 | 0x80);
            v >>= 7;
        }
        self.b.push(v as u8);
    }

    fn text(&mut self, t: &str) {
        self.n(t.len() as u32);
        self.b.extend(t.as_bytes());
    }

    fn fields(&mut self, fields: &[(&'static str, X)]) {
        self.n(fields.len() as u32);
        for (name, v) in fields {
            match self.names.iter().position(|n| n == name) {
                Some(i) => self.n(i as u32 + 1),
                None => {
                    self.names.push(name);
                    self.n((self.names.len() as u32).wrapping_neg());
                    self.text(name);
                }
            }
            self.value(v);
        }
    }

    fn value(&mut self, v: &X) {
        const CLASS: [u8; 16] = [7; 16];
        match v {
            X::Null => self.b.push(0),
            X::I(i) => {
                self.b.push(0x27);
                self.b.extend(i.to_le_bytes());
            }
            X::F(f) => {
                self.b.push(0x1F);
                self.b.extend(f.to_le_bytes());
            }
            X::T(t) => {
                self.b.push(0x2A);
                self.text(t);
            }
            X::Bytes(b) => {
                self.b.extend([3, 0x22]);
                self.n(b.len() as u32);
                self.b.extend(b);
            }
            X::Numbers(all) => {
                self.b.extend([3, 0x1F]);
                self.n(all.len() as u32);
                self.b.extend(all.iter().flat_map(|v| v.to_le_bytes()));
            }
            X::Object(o) => {
                self.b.push(1);
                self.b.extend(CLASS);
                self.fields(o);
            }
            X::Array(all) => {
                self.b.extend([3, 1]);
                self.b.extend(CLASS);
                self.n(all.len() as u32);
                for x in all {
                    let X::Object(o) = x else {
                        panic!("an array of objects")
                    };
                    self.fields(o);
                }
            }
            X::List(all) => {
                self.b.extend([2, 1]);
                self.b.extend(CLASS);
                self.n(all.len() as u32);
                all.iter().for_each(|x| self.value(x));
            }
        }
    }
}

pub fn blob(v: &X) -> Vec<u8> {
    let mut w = Writer {
        b: vec![0xC0, 0xDE, 0xAF, 0xFE, 1],
        ..Writer::default()
    };
    w.value(v);
    w.b
}

fn t(s: &str) -> X {
    X::T(s.into())
}

/// `TimeDelay`, `TimeBase`, `C0`, `C1`, `C2`, `C3`, `DM`: with a cubic term, sqrt(m/z + 4) is 30 at the time 100 + 500 * 30 + 0.25 * 900 + 0.001 * 27000 = 15 352 ns.
pub const LAW: [f64; 7] = [15_252.5, 0.5, 100.0, 4e6, 0.25, 0.001, 4.0];
/// The sample at that time: m/z 896.
pub const PEAK: usize = 199;
pub const POINTS: usize = 400;

#[derive(Clone)]
pub struct Pixel {
    pub spot: &'static str,
    pub date: String,
    pub counts: Vec<u32>,
    pub law: Option<[f64; 7]>,
    /// `MOTPOS`, the place of the target.
    pub motor: Option<String>,
    /// Declared as the largest count; -1 when nobody looked for it.
    pub most: Option<i64>,
}

impl Pixel {
    /// Four hundred samples over a floor of 3 counts, with a peak of 5000 counts on sample `PEAK`.
    pub fn new(spot: &'static str, second: u32) -> Pixel {
        let mut counts = vec![3; POINTS];
        counts[PEAK - 1..PEAK + 2].copy_from_slice(&[700, 5000, 650]);
        Pixel {
            spot,
            date: format!("2031-02-03T04:05:{second:02}.500+01:00"),
            counts,
            law: Some(LAW),
            motor: None,
            most: None,
        }
    }

    /// `DELAY` is the whole part of the start, as the maker writes it.
    fn parameters(&self) -> X {
        let one = |(k, v): (i64, X)| X::Object(vec![("Key", X::I(k)), ("Value", v)]);
        let group = |v: Vec<(i64, X)>| X::Array(v.into_iter().map(one).collect());
        X::Object(vec![
            (
                "IntValues",
                group(vec![
                    (1, X::I(15_252)),
                    (2, X::I(250)),
                    (3, X::I(1)),
                    (4, X::I(1)),
                    (5, X::I(2)),
                    (6, X::I(1)),
                    (99, X::I(1)),
                ]),
            ),
            (
                "StringValues",
                group(vec![
                    (10, t(&self.date)),
                    (11, t(self.spot)),
                    (12, t("0")),
                    (13, t("INVENTED.1")),
                    (14, t("flexControl 9.8.7")),
                    (15, t("<?xml version=\"1.0\"?><cs/>")),
                    (16, self.motor.as_deref().map_or(X::Null, t)),
                ]),
            ),
            (
                "DoubleValues",
                group(vec![
                    (20, X::F(0.5)),
                    (21, X::F(4e6)),
                    (22, X::F(100.0)),
                    (23, X::F(0.25)),
                ]),
            ),
            ("BlobValues", X::Null),
            ("IntArrayValues", X::Array(vec![])),
        ])
    }

    fn intensities(&self) -> X {
        let most = self.counts.iter().copied().max().map(i64::from);
        let most = self.most.or(most).unwrap_or(0);
        X::Object(vec![
            ("Intensities", X::Bytes(golomb_as(0xBCA3, &self.counts))),
            ("UncompressedPoints", X::I(self.counts.len() as i64)),
            ("NumberOfSummations", X::I(250)),
            ("MinIntensity", X::F(0.0)),
            ("MaxIntensity", X::F(most as f64)),
        ])
    }

    fn calibration(&self) -> Option<X> {
        let names = ["TimeDelay", "TimeBase", "C0", "C1", "C2", "C3", "DM"];
        let law = names.into_iter().zip(self.law?.map(X::F)).collect();
        Some(X::Object(vec![
            ("CalibrationResult", t("OK")),
            ("Coverage", X::Null),
            ("Transformator", X::Object(law)),
        ]))
    }
}

/// The names of the parameters by their number.
fn declarations(more: &[(i64, &str)]) -> X {
    let mut names = vec![
        (1, "DELAY"),
        (2, "NoSHOTS"),
        (3, "POLARI"),
        (4, "AQOP_m"),
        (5, "InstTyp"),
        (6, "EXPNO"),
        (10, "AQ_DATE"),
        (11, "SPOTNO"),
        (12, "CHIPNO"),
        (13, "InstrID"),
        (14, "FCVer"),
        (15, "CalStat"),
        (16, "MOTPOS"),
        (20, "DW"),
        (21, "ML1"),
        (22, "ML2"),
        (23, "ML3"),
    ];
    names.extend(more);
    let one = |(k, n): (i64, &str)| X::Object(vec![("PermanentName", t(n)), ("Key", X::I(k))]);
    X::Object(vec![(
        "Declarations",
        X::List(names.into_iter().map(one).collect()),
    )])
}

type Guid = (i64, i64);

/// A container with its index.
#[derive(Default)]
struct Store {
    data: Vec<u8>,
    places: Vec<Vec<V<'static>>>,
    members: Vec<Vec<V<'static>>>,
    relations: Vec<Vec<V<'static>>>,
    /// `MetaDataInt`, `MetaDataDouble` and `MetaDataString`.
    facts: [Vec<Vec<V<'static>>>; 3],
}

impl Store {
    fn put(&mut self, g: Guid, kind: i64, object: i64, v: &X) {
        let b = blob(v);
        self.data.extend([0xA1; 24]);
        let (at, size) = (self.data.len() as i64, b.len() as i64);
        self.places
            .push([g.0, g.1, kind, at, size].map(V::I).into());
        if !matches!(kind, 257 | 259 | 262) {
            self.members.push([1, 1, g.0, g.1, object].map(V::I).into());
        }
        self.data.extend(b);
    }

    fn files(self, sample: &str, n: u32) -> [(String, Vec<u8>); 2] {
        let [ints, reals, texts] = self.facts;
        let index = db_rows(&[
            ("ContainerIndex", "CREATE TABLE ContainerIndex(GuidA bigint NOT NULL, GuidB bigint NOT NULL, BlobResType bigint NOT NULL,Offset bigint NOT NULL, BlobSize bigint NOT NULL)", self.places),
            ("SandboxMember", "CREATE TABLE SandboxMember(SandboxGuidA bigint NOT NULL, SandboxGuidB bigint NOT NULL, ObjectGuidA bigint NOT NULL, ObjectGuidB bigint NOT NULL, ObjectResType bigint NOT NULL)", self.members),
            ("Relations", "CREATE TABLE Relations(FromGuidA bigint NOT NULL, FromGuidB bigint NOT NULL, ToGuidA bigint NOT NULL, ToGuidB bigint NOT NULL, RelationType int NOT NULL )", self.relations),
            ("MetaDataInt", "CREATE TABLE MetaDataInt(GuidA bigint NOT NULL, GuidB bigint NOT NULL, MetaDataId integer NOT NULL, Value bigint)", ints),
            ("MetaDataDouble", "CREATE TABLE MetaDataDouble(GuidA bigint NOT NULL, GuidB bigint NOT NULL, MetaDataId integer NOT NULL, Value double)", reals),
            ("MetaDataString", "CREATE TABLE MetaDataString(GuidA bigint NOT NULL, GuidB bigint NOT NULL, MetaDataId integer NOT NULL, Value text)", texts),
        ]);
        [
            (format!("{sample}/{RUN}_{n}.mcf"), self.data),
            (format!("{sample}/{RUN}_{n}.mcf_idx"), index),
        ]
    }
}

/// The index of the run: containers 1 and 2 hold raw data, 3 a result.
pub fn storage(program: &'static str) -> Vec<u8> {
    let ints = |rows: &[&[i64]]| -> Vec<Vec<V<'static>>> {
        rows.iter()
            .map(|r| r.iter().map(|&i| V::I(i)).collect())
            .collect()
    };
    db_rows(&[
        ("ListStreams", "CREATE TABLE ListStreams (Stream bigint UNIQUE, StreamLocked BOOL, SandboxGuidA bigint, SandboxGuidB bigint)", ints(&[&[1, 0, 11, 1], &[2, 0, 11, 2], &[3, 0, 11, 3]])),
        ("SandboxInfo", "CREATE TABLE SandboxInfo (sandboxGuidA bigint NOT NULL, sandboxGuidB bigint NOT NULL, sandboxType integer, hasCheckpoint BOOL)", ints(&[&[11, 1, 1, 0], &[11, 2, 1, 0], &[11, 3, 2, 0]])),
        ("DataSources", "CREATE TABLE DataSources(DataSourceId bigint PRIMARY KEY, ProgramName TEXT not null, ProgramVersion TEXT)", vec![vec![V::I(1), V::T(program), V::T("9.8.7")]]),
    ])
}

/// The GUID of pixel `k`: `00000a00-0000-0000-0k..-…`.
fn guid(k: usize) -> Guid {
    (0x0A00 + k as i64, -1 - k as i64)
}

/// A run with its files in the folder `sample`; a third container holds a spectrum made from the others, which no reader takes.
pub fn run(sample: &str, pixels: &[Pixel]) -> Vec<(String, Vec<u8>)> {
    run_of(sample, pixels, "flexControl", &[])
}

/// The same, written by `program`, with `more` names of parameters.
pub fn run_of(
    sample: &str,
    pixels: &[Pixel],
    program: &'static str,
    more: &[(i64, &str)],
) -> Vec<(String, Vec<u8>)> {
    let (mut raw, mut laws, mut sums) = (Store::default(), Store::default(), Store::default());
    raw.put((5, 5), 1, 520, &declarations(more));
    for (k, p) in pixels.iter().enumerate() {
        let g = guid(k);
        raw.put(g, 259, 256, &p.parameters());
        raw.put(g, 258, 256, &p.intensities());
        if let Some(c) = p.calibration() {
            let own = (0x0C00 + k as i64, 1);
            laws.put(own, 1, 516, &c);
            laws.relations
                .push([own.0, own.1, g.0, g.1, 4].map(V::I).into());
        }
    }
    sums.put((9, 9), 258, 256, &pixels[0].intensities());
    let mut all = vec![(format!("{sample}/Storage.mcf_idx"), storage(program))];
    all.extend(raw.files(sample, 1));
    all.extend(laws.files(sample, 2));
    all.extend(sums.files(sample, 3));
    all
}

/// Three pixels, listed out of order.
pub fn image() -> Vec<Pixel> {
    vec![
        Pixel::new("R00X012Y035", 30),
        Pixel::new("R00X012Y034", 10),
        Pixel::new("R00X013Y034", 20),
    ]
}
