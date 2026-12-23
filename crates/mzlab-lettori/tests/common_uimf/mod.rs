//! A writer of `.UIMF` files with invented numbers (docs/agenti/uimf.md), in the new layout of the parameters (a row each) and in the old one (a column each).
#![allow(dead_code)]

use super::common_sqlite::{db_rows, V};

/// The points of one scan: bin and counts.
pub struct Scan {
    pub frame: i64,
    pub scan: i64,
    pub points: Vec<(u32, i32)>,
}

pub struct Run {
    pub globals: Vec<(&'static str, String)>,
    /// Number and parameters of each frame.
    pub frames: Vec<(i64, Vec<(&'static str, String)>)>,
    pub scans: Vec<Scan>,
    pub old: bool,
}

/// The bin of the m/z `root`², with the calibration of `run`: `(0.5 · (bin / 1000 − 0.1))²`.
pub fn bin(root: u32) -> u32 {
    root * 2000 + 100
}

fn frame(kind: i64, start: &str) -> Vec<(&'static str, String)> {
    [
        ("StartTime", start.to_string()),
        ("FrameType", kind.to_string()),
        ("Accumulations", "4".into()),
        ("AverageTOFLength", "100000".into()),
        ("CalibrationSlope", "0.5".into()),
        ("CalibrationIntercept", "0.1".into()),
        ("Decoded", "0".into()),
        ("MPBitOrder", "0".into()),
    ]
    .into()
}

/// Two MS frames, one MS/MS frame and one of calibration; the first has a scan too long for its page.
pub fn run() -> Run {
    let scan = |frame, scan, points: &[(u32, i32)]| Scan {
        frame,
        scan,
        points: points.to_vec(),
    };
    let long: Vec<(u32, i32)> = (0..3000)
        .map(|i| (bin(30) + 2 * i, 1 + i as i32 % 7))
        .collect();
    Run {
        globals: [
            ("InstrumentName", "IMS invented"),
            ("DateStarted", "1/2/2015 3:04:05 PM"),
            ("NumFrames", "4"),
            ("Bins", "100000"),
            ("BinWidth", "1"),
            ("TOFCorrectionTime", "0"),
            ("TOFIntensityType", "ADC"),
            ("DatasetType", "HMS"),
        ]
        .map(|(n, v)| (n, v.to_string()))
        .into(),
        frames: vec![
            (1, frame(1, "0.5")),
            (2, frame(2, "0.75")),
            (3, frame(3, "1")),
            (4, frame(1, "1.25")),
        ],
        scans: vec![
            // the same bin in two scans: one point of the spectrum, two of the frame
            scan(1, 10, &[(bin(10), 5), (bin(10) + 1, 40), (bin(20), 7)]),
            scan(1, 12, &[(bin(10) + 1, 60), (bin(20) + 9, 3)]),
            Scan {
                frame: 1,
                scan: 13,
                points: long,
            },
            scan(1, 14, &[]),
            scan(2, 10, &[(bin(8), 11)]),
            scan(3, 1, &[(bin(12), 1000)]),
            // a bin before the time zero has no m/z
            scan(4, 20, &[(50, 9), (bin(11), 21)]),
        ],
        old: false,
    }
}

/// LZF of the numbers of a scan, as literals alone.
fn intensities(points: &[(u32, i32)]) -> Vec<u8> {
    let (mut v, mut at) = (Vec::new(), 0);
    for &(bin, y) in points {
        if bin > at {
            v.extend((-((bin - at) as i32)).to_le_bytes());
        }
        v.extend(y.to_le_bytes());
        at = bin + 1;
    }
    let mut out = Vec::new();
    for part in v.chunks(32) {
        out.push(part.len() as u8 - 1);
        out.extend(part);
    }
    out
}

fn number(s: &str) -> V<'_> {
    s.parse().map_or(V::T(s), V::R)
}

pub fn file(run: &Run) -> Vec<u8> {
    let blobs: Vec<Vec<u8>> = run.scans.iter().map(|s| intensities(&s.points)).collect();
    let scans = run.scans.iter().zip(&blobs).map(|(s, b)| {
        let y = s.points.iter().map(|p| i64::from(p.1));
        vec![
            V::I(s.frame),
            V::I(s.scan),
            V::I(s.points.len() as i64),
            V::I(y.clone().max().unwrap_or(0)),
            V::R(0.0),
            V::I(y.sum()),
            V::B(b),
        ]
    });
    let scans = (
        "Frame_Scans",
        "CREATE TABLE Frame_Scans (FrameNum INTEGER NOT NULL, ScanNum INTEGER NOT NULL, NonZeroCount INTEGER NOT NULL, BPI INTEGER NOT NULL, BPI_MZ DOUBLE NOT NULL, TIC INTEGER NOT NULL, Intensities BLOB)",
        scans.collect::<Vec<_>>(),
    );
    if run.old {
        let columns = |v: &[(&str, String)]| {
            let c: Vec<String> = v.iter().map(|p| format!("{} DOUBLE", p.0)).collect();
            c.join(", ")
        };
        let first = run.frames.first().map_or(&[][..], |f| &f.1);
        let (g, f) = (
            format!("CREATE TABLE Global_Parameters ({})", columns(&run.globals)),
            format!(
                "CREATE TABLE Frame_Parameters (FrameNum INT, {})",
                columns(first)
            ),
        );
        let globals = vec![run.globals.iter().map(|p| number(&p.1)).collect()];
        let frames = run.frames.iter().map(|(n, v)| {
            let row = v.iter().map(|p| number(&p.1));
            std::iter::once(V::I(*n)).chain(row).collect()
        });
        return db_rows(&[
            ("Global_Parameters", &g, globals),
            ("Frame_Parameters", &f, frames.collect()),
            scans,
        ]);
    }
    let names: Vec<&str> = run
        .frames
        .first()
        .map_or(vec![], |f| f.1.iter().map(|p| p.0).collect());
    let id = |n: &str| V::I(names.iter().position(|x| *x == n).unwrap() as i64 + 1);
    let mut frames = Vec::new();
    for (n, v) in &run.frames {
        frames.extend(v.iter().map(|p| vec![V::I(*n), id(p.0), V::T(&p.1)]));
    }
    db_rows(&[
        (
            "Global_Params",
            "CREATE TABLE Global_Params (ParamID INTEGER NOT NULL, ParamName TEXT NOT NULL, ParamValue TEXT, ParamDataType TEXT NOT NULL, ParamDescription TEXT NULL)",
            (1..).zip(&run.globals).map(|(i, p)| vec![V::I(i), V::T(p.0), V::T(&p.1), V::T("string"), V::N]).collect(),
        ),
        (
            "Frame_Param_Keys",
            "CREATE TABLE Frame_Param_Keys (ParamID INTEGER NOT NULL, ParamName TEXT NOT NULL, ParamDataType TEXT NOT NULL, ParamDescription TEXT NULL)",
            names.iter().map(|n| vec![id(n), V::T(n), V::T("string"), V::N]).collect(),
        ),
        (
            "Frame_Params",
            "CREATE TABLE Frame_Params (FrameNum INTEGER NOT NULL, ParamID INTEGER NOT NULL, ParamValue TEXT)",
            frames,
        ),
        scans,
    ])
}
