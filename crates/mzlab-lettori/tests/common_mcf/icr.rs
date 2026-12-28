//! An FT-ICR imaging run in `.mcf` containers with invented numbers (docs/agenti/bruker-mcf.md): what ftmsControl writes beside an empty `ser`.
use super::{guid, t, Guid, Store, X};
use crate::common_sqlite::{db_rows, V};
use std::io::Write;

/// The points kept of a spectrum of `SIZE`, up to the frequency `HIGH`.
pub const POINTS: usize = 600;
pub const SIZE: f64 = 1024.0;
pub const HIGH: f64 = 500_000.0;
/// `alpha`, `beta` and `frequencyHigh`: ML3, ML2 and ML1.
pub const LAW: [f64; 3] = [2.0e6, -12.5, 1.6e8];
/// The point of the ion, and where its line is.
pub const PEAK: usize = 300;
pub const LINE: f64 = 300.25;

/// The m/z at a point of the profile: `f = ML1/m + ML3/m\u{b2} + ML2`.
pub fn mz(point: f64) -> f64 {
    let f = HIGH * (1.0 - point / SIZE) - LAW[1];
    (LAW[2] + (LAW[2] * LAW[2] + 4.0 * LAW[0] * f).sqrt()) / (2.0 * f)
}

#[derive(Clone)]
pub struct Shot {
    pub spot: &'static str,
    pub seconds: f64,
    pub mode: i64,
    pub profile: bool,
    pub calibrated: bool,
    /// Declared as the largest intensity.
    pub most: Option<f64>,
    /// The ion that was broken.
    pub ion: Option<f64>,
}

impl Shot {
    pub fn new(spot: &'static str, seconds: f64) -> Shot {
        Shot {
            spot,
            seconds,
            mode: 5,
            profile: true,
            calibrated: true,
            most: None,
            ion: None,
        }
    }
}

/// The profile: nothing but the ion, as the maker's data reduction leaves it.
fn samples() -> Vec<f32> {
    let mut y = vec![0.0; POINTS];
    y[PEAK - 1..PEAK + 2].copy_from_slice(&[700.5, 5000.25, 1650.0]);
    y
}

fn zlib(y: &[f32]) -> Vec<u8> {
    let raw: Vec<u8> = y.iter().flat_map(|v| v.to_le_bytes()).collect();
    let mut w = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    w.write_all(&raw).unwrap();
    w.finish().unwrap()
}

fn declarations() -> X {
    let names = [
        (1, "Calmet"),
        (2, "SI"),
        (3, "NumLaserShots"),
        (10, "ML1"),
        (11, "ML2"),
        (12, "ML3"),
        (13, "SW_h"),
        (20, "PATCHNO"),
        (21, "AMS_Priority_Masses"),
    ];
    let one = |(k, n)| X::Object(vec![("PermanentName", t(n)), ("Key", X::I(k))]);
    X::Object(vec![("Declarations", X::List(names.map(one).into()))])
}

fn parameters(s: &Shot) -> X {
    let one = |(k, v): (i64, X)| X::Object(vec![("Key", X::I(k)), ("Value", v)]);
    let group = |v: Vec<(i64, X)>| X::Array(v.into_iter().map(one).collect());
    let [c1, c2, c3] = LAW.map(X::F);
    let ints = vec![(1, X::I(s.mode)), (2, X::I(SIZE as i64)), (3, X::I(20))];
    let reals = vec![(10, c3), (11, c2), (12, c1), (13, X::F(HIGH))];
    let texts = vec![(20, t(s.spot)), (21, t("<masslistarray></masslistarray>"))];
    X::Object(vec![
        ("IntValues", group(ints)),
        ("StringValues", group(texts)),
        ("DoubleValues", group(reals)),
    ])
}

fn calibration(s: &Shot) -> X {
    let [c1, c2, c3] = LAW.map(X::F);
    let law = vec![
        ("alpha", c1),
        ("beta", c2),
        ("frequencyHigh", c3),
        ("spaceChargeInformation", X::Null),
        ("frequencyLow", X::F(HIGH / 4.0)),
        ("frequencyWidth", X::F(HIGH)),
        ("size", X::I(SIZE as i64)),
        ("calibMode", X::I(s.mode)),
    ];
    X::Object(vec![("Transformator", X::Object(law))])
}

/// The names of the facts by their number.
const FACTS: [(i64, &str); 14] = [
    (6, "pPolarity"),
    (9, "pMSLevel"),
    (23, "pRT"),
    (24, "pTic"),
    (26, "pIntMax"),
    (28, "pHighResMass"),
    (31, "pAcqProgName"),
    (32, "pAcqProgVer"),
    (34, "pDateTime"),
    (35, "pOperator"),
    (36, "pInstrDesc"),
    (37, "pAcqMethod"),
    (38, "pInstrSerNum"),
    (64, "pSpotNo"),
];

fn storage() -> Vec<u8> {
    let ints = |rows: &[&[i64]]| -> Vec<Vec<V<'static>>> {
        let row = |r: &&[i64]| r.iter().map(|&i| V::I(i)).collect();
        rows.iter().map(row).collect()
    };
    let texts = [
        (31, "ftmsControl"),
        (32, "9.8.7"),
        (34, "2031-02-03T04:05:06.500+01:00"),
        (35, "Somebody"),
        (36, "solariX XR"),
        (37, "Invented"),
        (38, "7"),
    ];
    let texts = texts.map(|(k, v)| vec![V::I(11), V::I(1), V::I(k), V::T(v)]);
    let names = FACTS.map(|(k, n)| vec![V::I(k), V::T(n)]);
    db_rows(&[
        ("ListStreams", "CREATE TABLE ListStreams (Stream bigint UNIQUE, StreamLocked BOOL, SandboxGuidA bigint, SandboxGuidB bigint)", ints(&[&[1, 0, 11, 1], &[2, 0, 11, 2]])),
        ("SandboxInfo", "CREATE TABLE SandboxInfo (sandboxGuidA bigint NOT NULL, sandboxGuidB bigint NOT NULL, sandboxType integer, hasCheckpoint BOOL)", ints(&[&[11, 1, 1, 0], &[11, 2, 1, 0]])),
        ("DataSources", "CREATE TABLE DataSources(DataSourceId bigint PRIMARY KEY, ProgramName TEXT not null, ProgramVersion TEXT)", vec![vec![V::I(1), V::T("unknown"), V::T("unknown")]]),
        ("MetadataId", "CREATE TABLE MetadataId(metadataId integer, permanentName TEXT)", names.into()),
        ("MetaDataString", "CREATE TABLE MetaDataString(GuidA bigint NOT NULL, GuidB bigint NOT NULL, MetaDataId integer NOT NULL, Value text)", texts.into()),
    ])
}

/// Polarity 1 is negative.
fn facts(store: &mut Store, g: Guid, s: &Shot) {
    let row = |k: i64, v: V<'static>| vec![V::I(g.0), V::I(g.1), V::I(k), v];
    let level = i64::from(s.ion.is_some());
    store.facts[0].extend([row(6, V::I(1)), row(9, V::I(level))]);
    store.facts[1].extend([
        row(23, V::R(s.seconds)),
        row(24, V::R(5100.5)),
        row(26, V::R(5100.5)),
        row(28, V::R(s.ion.unwrap_or(0.0))),
    ]);
    store.facts[2].push(row(64, V::T(s.spot)));
}

/// The files of a run in the folder `sample`, with the empty `ser` and the method of the acquisition.
pub fn run(sample: &str, shots: &[Shot]) -> Vec<(String, Vec<u8>)> {
    let (mut raw, mut laws) = (Store::default(), Store::default());
    let serial = X::Object(vec![("SerialNumber", t("1234.007"))]);
    raw.put((5, 4), 1, 513, &serial);
    raw.put((5, 5), 1, 520, &declarations());
    for (k, s) in shots.iter().enumerate() {
        let g = guid(k);
        raw.put(g, 259, 256, &parameters(s));
        if s.profile {
            let y = samples();
            let most = s.most.unwrap_or(5000.25);
            let v = X::Object(vec![
                ("Intensities", X::Bytes(zlib(&y))),
                ("UncompressedPoints", X::I(y.len() as i64)),
                ("MinIntensity", X::F(0.0)),
                ("MaxIntensity", X::F(most)),
            ]);
            raw.put(g, 258, 256, &v);
        }
        let v = X::Object(vec![
            ("Indexes", X::Numbers(vec![LINE])),
            ("Intensities", X::Numbers(vec![5100.5])),
        ]);
        raw.put(g, 257, 256, &v);
        facts(&mut raw, g, s);
        if s.calibrated {
            let own = (0x0C00 + k as i64, 1);
            laws.put(own, 1, 516, &calibration(s));
            let pair = [own.0, own.1, g.0, g.1, 4].map(V::I);
            laws.relations.push(pair.into());
        }
    }
    let mut all = vec![
        (format!("{sample}/Storage.mcf_idx"), storage()),
        (format!("{sample}/ser"), Vec::new()),
    ];
    all.extend(raw.files(sample, 1));
    all.extend(laws.files(sample, 2));
    all
}

/// Three pixels, listed out of order.
pub fn image() -> Vec<Shot> {
    vec![
        Shot::new("R00X012Y035", 30.0),
        Shot::new("R00X012Y034", 3.0),
        Shot::new("R00X013Y034", 15.0),
    ]
}
