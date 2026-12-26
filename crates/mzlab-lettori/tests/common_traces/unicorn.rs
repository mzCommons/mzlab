//! Results of UNICORN with invented values: `.res` of the old versions and the zip of the new ones.

use super::{put, zip};

fn fixed(t: &str, n: usize) -> Vec<u8> {
    let mut b = t.as_bytes().to_vec();
    b.resize(n, 0);
    b
}

fn axis(name: &str, unit: &str, factor: f64) -> Vec<u8> {
    let mut b = vec![0u8; 78];
    put(&mut b, 4, name.as_bytes());
    put(&mut b, 44, unit.as_bytes());
    put(&mut b, 62, &factor.to_le_bytes());
    b
}

/// A curve against the volume (counts of 0.01 ml), a point every 0.1 min.
fn curve(unit: &str, factor: f64, points: &[(i32, i32)]) -> (Vec<u8>, Vec<u8>) {
    let axes = [
        vec![0; 6],
        axis("Time", "min", 0.1),
        axis("Volume", "ml", 0.01),
        axis("Value", unit, factor),
    ];
    let rows = points
        .iter()
        .flat_map(|(v, y)| [v.to_le_bytes(), y.to_le_bytes()].concat());
    (axes.concat(), rows.collect())
}

fn marks(of: &[(f64, f64, &str)]) -> (Vec<u8>, Vec<u8>) {
    let row = |(min, ml, t): &(f64, f64, &str)| {
        [
            min.to_le_bytes().to_vec(),
            ml.to_le_bytes().to_vec(),
            fixed(t, 164),
        ]
        .concat()
    };
    (vec![0; 6], of.iter().flat_map(row).collect())
}

pub fn res() -> Vec<u8> {
    let points = [(0, 0), (10, 1500), (20, -200)];
    let blocks = [
        ("run:1_UV", [0x01, 0x14], curve("mAU", 0.01, &points)),
        (
            "run:1_Cond",
            [0x02, 0x14],
            curve("mS/cm", 0.1, &[(0, 10), (10, 20), (20, 30)]),
        ),
        (
            "run:1_Fractions",
            [0x44, 0x04],
            marks(&[(0.1, 0.1, "A1"), (0.2, 0.2, "Waste")]),
        ),
        ("run:1_Inject", [0x46, 0x04], marks(&[(0.05, 0.05, "1")])),
        (
            "run:1_Logbook",
            [0x48, 0x04],
            marks(&[(
                0.0,
                0.0,
                "Method Run 02.01.2024, 18:00:00, Method : invented",
            )]),
        ),
    ];
    let from = 686 + 344 * blocks.len();
    let mut b = vec![0u8; from];
    put(&mut b, 0, &[0x11, 0x47, 0x11, 0x47]);
    put(&mut b, 12, &(from as u32).to_le_bytes());
    put(&mut b, 24, b"UNICORN 3.10");
    put(&mut b, 118, b"Nobody");
    for (k, (name, kind, (axes, rows))) in blocks.iter().enumerate() {
        let (at, start) = (686 + 344 * k, b.len());
        put(&mut b, at + 6, kind);
        put(&mut b, at + 8, name.as_bytes());
        let numbers = [axes.len() + rows.len(), 0, start, axes.len()];
        for (j, n) in numbers.iter().enumerate() {
            put(&mut b, at + 304 + 4 * j, &(*n as u32).to_le_bytes());
        }
        b.extend(axes);
        b.extend(rows);
    }
    b
}

/// An array of numbers as .NET writes it.
fn array(v: &[f32]) -> Vec<u8> {
    let mut b = vec![
        0, 1, 0, 0, 0, 0xff, 0xff, 0xff, 0xff, 1, 0, 0, 0, 0, 0, 0, 0, 0x0f, 1, 0, 0, 0,
    ];
    b.extend((v.len() as u32).to_le_bytes());
    b.push(0x0b);
    b.extend(v.iter().flat_map(|v| v.to_le_bytes()));
    b.push(0x0b);
    b
}

fn points(values: &[f32], volumes: &[f32]) -> Vec<u8> {
    let bare = |v: &[f32]| v.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>();
    let mut b = zip(&[
        ("CoordinateData.Amplitudes", array(values)),
        ("CoordinateData.Volumes", bare(volumes)),
        (
            "CoordinateData.AmplitudesDataType",
            b"<string>System.Single[]</string>".to_vec(),
        ),
    ]);
    // the program leaves zeros after the archive
    b.extend([0; 40]);
    b
}

fn described(name: &str, by: &str, step: f64, unit: &str, file: &str) -> String {
    format!(
        "<Curve CurveDataType=\"UV\"><Name>{name}</Name><IsoChroneType>{by}</IsoChroneType><DistanceBetweenPoints>{step}</DistanceBetweenPoints>\
         <DistanceToStartPoint>0</DistanceToStartPoint><TimeUnit>min</TimeUnit><AmplitudeUnit>{unit}</AmplitudeUnit><VolumeUnit>ml</VolumeUnit>\
         <CurvePoints><CurvePoint><BinaryCurvePointsFileName>{file}</BinaryCurvePointsFileName></CurvePoint></CurvePoints></Curve>"
    )
}

/// The export of a run: a curve against the time, one against the volume, a tube and an injection.
pub fn export() -> Vec<u8> {
    let event = |kind: &str, text: &str| {
        format!(
            "<EventCurve EventCurveType=\"{kind}\"><Events><Event EventType=\"Method\"><EventTime>0.5</EventTime><EventVolume>1</EventVolume>\
             <EventText>{text}</EventText></Event></Events></EventCurve>"
        )
    };
    let chart = format!(
        "<?xml version=\"1.0\"?><Chromatogram UNICORNVersion=\"7.0\"><ChromatogramName>Chromatogram 1</ChromatogramName>\
         <MethodStartTime>2024-01-02T18:00:00.25</MethodStartTime><Curves>{}{}</Curves><EventCurves>{}{}</EventCurves></Chromatogram>",
        described("UV 1_280", "Time", 0.5, "mAU", "Chrom.1_1_True"),
        described("Conc B &amp; wash", "Volume", 1.0, "%", "Chrom.1_2_True"),
        event("Fraction", "1.A.1"),
        event("Injection", ""),
    );
    let result = "<?xml version=\"1.0\"?><Result><Name>Invented result</Name><SystemName>Invented pure</SystemName></Result>";
    zip(&[
        ("Result.xml", result.into()),
        ("Chrom.1.Xml", chart.into()),
        (
            "Chrom.1_1_True",
            points(&[0.5, 10.0, -1.0], &[0.0, 1.0, 2.0]),
        ),
        ("Chrom.1_2_True", points(&[0.0, 50.0], &[0.0, 1.0])),
    ])
}
