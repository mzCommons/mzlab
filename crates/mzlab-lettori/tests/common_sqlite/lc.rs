//! What the LC measured beside a Bruker run (`chromatography-data.sqlite`), with invented values.
use super::{db_rows, V};

const TRACES: &str = "CREATE TABLE TraceSources (Id INTEGER PRIMARY KEY, Description TEXT, Instrument TEXT, InstrumentId TEXT, Type INTEGER, Unit INTEGER, TimeOffset REAL, Color INTEGER)";
const CHUNKS: &str = "CREATE TABLE TraceChunks (Trace INTEGER, Times BLOB, Intensities BLOB)";
const DETECTORS: &str = "CREATE TABLE SpectrumSources (Id INTEGER PRIMARY KEY, Description TEXT, Instrument TEXT, InstrumentId TEXT, XAxis BLOB, XAxisUnit INTEGER, YAxisUnit INTEGER, TimeOffset REAL)";
const SPECTRA: &str = "CREATE TABLE Spectra (Source INTEGER, Time REAL, Intensities BLOB)";

fn f64s(v: &[f64]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

fn f32s(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

fn source<'a>(id: i64, text: &'a str, device: &'a str, kind: i64, unit: i64) -> Vec<V<'a>> {
    let (i, r) = (V::I, V::R(0.0));
    vec![
        i(id),
        V::T(text),
        V::T(device),
        V::N,
        i(kind),
        i(unit),
        r,
        i(0),
    ]
}

/// Two pumps, a UV signal in two chunks out of turn, a mass chromatogram and a diode array of three wavelengths.
pub fn file() -> Vec<u8> {
    let t = |v: &[f64]| f64s(v);
    let (early, late) = (t(&[0.0, 30.0]), t(&[60.0, 90.0]));
    let y = |v: &[f32]| f32s(v);
    let (low, high, cut) = (y(&[1.0, 2.0]), y(&[3.0, 4.0]), vec![0u8; 7]);
    let (axis, odd) = (t(&[200.0, 201.0, 203.0]), y(&[9.0, 9.0]));
    let (first, second) = (y(&[1.0, 2.0, 3.0]), y(&[4.0, 5.0, 6.5]));
    db_rows(&[
        (
            "TraceSources",
            TRACES,
            vec![
                source(1, "BPC,+MS", "MS", 1, 6),
                source(2, "UV 254 nm - [mAU]", "Detector", 3, 9),
                source(3, "Pressure - [bar]", "Pump 1", 4, 3),
                source(4, "Pressure - [bar]", "Pump 2", 4, 3),
                source(5, "Flow - [\u{b5}l/min]", "Pump 1", 6, 2),
                source(6, "Oven", "Oven", 7, 5),
                source(7, "Never written - [%]", "Pump 1", 5, 4),
                source(8, "Cut - [%]", "Pump 1", 5, 4),
                source(9, "DAD: Signal A, 250 nm", "Detector", 3, 6),
            ],
        ),
        (
            "TraceChunks",
            CHUNKS,
            vec![
                vec![V::I(1), V::B(&early), V::B(&low)],
                vec![V::I(2), V::B(&late), V::B(&high)],
                vec![V::I(2), V::B(&early), V::B(&low)],
                vec![V::I(3), V::B(&early), V::B(&low)],
                vec![V::I(4), V::B(&early), V::B(&high)],
                // the driver that writes its points again
                vec![V::I(5), V::B(&early), V::B(&low)],
                vec![V::I(5), V::B(&early), V::B(&low)],
                vec![V::I(6), V::B(&early), V::B(&low)],
                vec![V::I(8), V::B(&early), V::B(&low)],
                vec![V::I(8), V::B(&late), V::B(&cut)],
                vec![V::I(9), V::B(&early), V::B(&low)],
            ],
        ),
        (
            "SpectrumSources",
            DETECTORS,
            vec![vec![
                V::I(1),
                V::T("DAD"),
                V::T("Detector"),
                V::N,
                V::B(&axis),
                V::I(17),
                V::I(9),
                V::R(0.0),
            ]],
        ),
        (
            "Spectra",
            SPECTRA,
            vec![
                vec![V::I(1), V::R(60.0), V::B(&second)],
                vec![V::I(1), V::R(30.0), V::B(&first)],
                vec![V::I(1), V::R(90.0), V::B(&odd)],
            ],
        ),
    ])
}
