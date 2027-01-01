//! A synthetic ion-mobility `.d` (Agilent 6560): frames divided into drift bins, laid out as the xsd files say. Invented numbers, no code of the reader.
#![allow(dead_code)]

pub type Members = Vec<(String, Vec<u8>)>;

/// (name, type) of the fields of `MSScan.bin`.
const SCAN: [(&str, &str); 22] = [
    ("ScanID", "int"),
    ("FrameID", "short"),
    ("BaseAbund", "int"),
    ("BaseMsBin", "int"),
    ("DetectorGain", "short"),
    ("DriftBin", "short"),
    ("FirstNonzeroMsBin", "int"),
    ("LastNonzeroMsBin", "int"),
    ("TIC", "double"),
    ("TfsBasePeakAbund", "double"),
    ("TfsBasePeakMz", "double"),
    ("MsProfSpecFmtId", "short"),
    ("MsProfByteCount", "int"),
    ("MsProfOffset", "long"),
    ("MsProfPointCount", "int"),
    ("MsProfFullByteCount", "int"),
    ("MsPeakSpecFmtId", "short"),
    ("MsPeakByteCount", "int"),
    ("MsPeakOffset", "long"),
    ("MsPeakPointCount", "int"),
    ("MsPeakMaxX", "double"),
    ("MsPeakMinX", "double"),
];
/// The same for `IMSFrame.bin`.
const FRAME: [(&str, &str); 14] = [
    ("FrameId", "short"),
    ("FrameMethodId", "short"),
    ("TimeSegmentId", "short"),
    ("CycleNumber", "short"),
    ("FragClass", "short"),
    ("FragEnergy", "float"),
    ("FrameBaseAbund", "double"),
    ("FrameScanTime", "double"),
    ("FrameTic", "double"),
    ("IsolationStartMz", "double"),
    ("IsolationMz", "double"),
    ("IsolationEndMz", "double"),
    ("MassCalOffset", "long"),
    ("NumTransients", "short"),
];

pub const POINTS: usize = 4000;
/// Nanoseconds of the first point and of a point.
pub const X0: f64 = 20_000.0;
pub const DX: f64 = 2.0;
/// Milliseconds of a drift bin.
pub const PERIOD: f64 = 0.125;
/// (slope, start) of the two records of `MSMassCal.bin`; every frame takes their mean.
/// `MassCalOffset` names the byte of one, in turn.
pub const CAL: [(f64, f64); 2] = [(0.000_80, 10.0), (0.000_82, 14.0)];

/// The m/z of point `i` by the mean calibration of the run.
pub fn mz(i: usize) -> f64 {
    let (a, t0) = ((CAL[0].0 + CAL[1].0) / 2.0, (CAL[0].1 + CAL[1].1) / 2.0);
    (a * (X0 + i as f64 * DX - t0)).powi(2)
}

/// A frame: the points (index, counts) of its drift bins, numbered from 1.
#[derive(Clone, Default)]
pub struct Frame {
    pub time: f64,
    /// 1 no fragmentation, 2 fragmentation.
    pub class: i16,
    pub isolation: Option<(f64, f64, f64)>,
    pub energy: f32,
    pub bins: Vec<Vec<(usize, i32)>>,
    /// Counts the stored sum has and no bin does.
    pub stray: Vec<(usize, i32)>,
    /// Counts `FrameTic` has and nothing else does: weak points a program dropped after the acquisition.
    pub dropped: f64,
}

impl Frame {
    /// The counts of its bins added, by point.
    pub fn sum(&self) -> std::collections::BTreeMap<usize, i64> {
        let mut m = std::collections::BTreeMap::new();
        for (i, y) in self.bins.iter().flatten() {
            *m.entry(*i).or_insert(0) += i64::from(*y);
        }
        m
    }
}

/// Four frames of six bins: MS1, all-ion fragments, MS1 whose stored sum has a few counts more, fragments of an isolated ion.
pub fn frames() -> Vec<Frame> {
    let peak = |at: usize, top: i32| vec![(at, top / 4), (at + 1, top), (at + 2, top / 3)];
    let bins = |shift: usize| {
        let mut wide = peak(900 + shift, 70_000);
        wide.extend(peak(2500, 40));
        vec![
            Vec::new(),
            peak(900 + shift, 400),
            wide,
            [peak(901 + shift, 120), peak(3997, 9)].concat(),
            Vec::new(),
            peak(40, 5),
        ]
    };
    let f = |time: f64, class: i16, shift: usize| Frame {
        time,
        class,
        bins: bins(shift),
        ..Frame::default()
    };
    vec![
        f(0.5, 1, 0),
        f(0.6, 2, 300),
        Frame {
            stray: vec![(901, 3), (3990, 2)],
            ..f(0.7, 1, 0)
        },
        Frame {
            isolation: Some((399.0, 400.0, 401.5)),
            energy: 22.5,
            ..f(0.8, 2, 700)
        },
    ]
}

/// The run-length stream of `points`: a value above zero is a count, a negative one skips `-v / 4` zeros and gives the width of the values after it.
fn block(points: &[(usize, i32)]) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend(X0.to_le_bytes());
    b.extend(DX.to_le_bytes());
    b.extend((POINTS as u32 | 0x9000_0000).to_le_bytes());
    let put = |b: &mut Vec<u8>, v: i32, width: usize| b.extend(&v.to_le_bytes()[..width]);
    let (mut at, mut width) = (0, 4);
    for (k, &(i, y)) in points.iter().enumerate() {
        let own = match y {
            0..=127 => 1,
            128..=32_767 => 2,
            _ => 4,
        };
        // the first word is the zeros before the first count; a width code follows wherever the width or the place changes
        if k == 0 {
            put(&mut b, -(i as i32), 4);
            (at, width) = (i, 4);
        }
        if i > at || own != width {
            let code = [0, 1, 2, 0, 3][own];
            let skip = (i - at) as i32;
            // a narrow word cannot hold a long run of zeros: widen first
            if width < 4 {
                put(&mut b, -3, width);
            }
            put(&mut b, -(skip * 4 + code), 4);
            width = own;
        }
        put(&mut b, y, width);
        at = i + 1;
    }
    b
}

fn xsd(of: &str, fields: &[(&str, &str)]) -> Vec<u8> {
    let t: String = fields
        .iter()
        .map(|(n, t)| format!("<xs:element name=\"{n}\" type=\"xs:{t}\"/>"))
        .collect();
    format!("<?xml version=\"1.0\"?><xs:schema xmlns:xs=\"http://www.w3.org/2001/XMLSchema\"><xs:complexType name=\"{of}\"><xs:sequence>{t}</xs:sequence></xs:complexType></xs:schema>").into_bytes()
}

/// A record: the values given by name, 0 for the others.
fn record(fields: &[(&str, &str)], set: &[(&str, f64)]) -> Vec<u8> {
    let mut b = Vec::new();
    for (name, ty) in fields {
        let v = set.iter().find(|s| s.0 == *name).map_or(0.0, |s| s.1);
        match *ty {
            "short" => b.extend((v as i16).to_le_bytes()),
            "int" => b.extend((v as i32).to_le_bytes()),
            "long" => b.extend((v as i64).to_le_bytes()),
            "float" => b.extend((v as f32).to_le_bytes()),
            _ => b.extend(v.to_le_bytes()),
        }
    }
    b
}

fn head(len: usize, at: usize) -> Vec<u8> {
    let mut b = vec![0u8; len];
    b[at..at + 4].copy_from_slice(&(len as i32).to_le_bytes());
    b
}

/// The files of `x.d` with `frames`; `gate`: `ImsGateMode` (2 is a multiplexed gate).
pub fn folder(frames: &[Frame], gate: u8) -> Members {
    let (mut scan, mut frame, mut prof) = (head(296, 88), head(100, 72), vec![0u8; 68]);
    for (k, f) in frames.iter().enumerate() {
        let mut whole: Vec<(usize, i32)> = f.sum().iter().map(|(i, y)| (*i, *y as i32)).collect();
        for (i, y) in &f.stray {
            match whole.iter_mut().find(|p| p.0 == *i) {
                Some(p) => p.1 += y,
                None => whole.push((*i, *y)),
            }
        }
        whole.sort_unstable();
        let tic = |p: &[(usize, i32)]| p.iter().map(|p| f64::from(p.1)).sum::<f64>();
        for (n, p) in std::iter::once(&whole).chain(&f.bins).enumerate() {
            let b = block(p);
            let top = p.iter().copied().max_by_key(|p| p.1).unwrap_or((0, 0));
            scan.extend(record(
                &SCAN,
                &[
                    ("ScanID", (k * 7 + n) as f64),
                    ("FrameID", k as f64 + 1.0),
                    ("DriftBin", n as f64),
                    ("TIC", tic(p)),
                    ("BaseAbund", f64::from(top.1)),
                    ("TfsBasePeakMz", mz(top.0)),
                    ("MsProfSpecFmtId", 1.0),
                    ("MsProfByteCount", b.len() as f64),
                    ("MsProfOffset", prof.len() as f64),
                    ("MsProfPointCount", POINTS as f64),
                ],
            ));
            prof.extend(b);
        }
        let (a, t, z) = f.isolation.unwrap_or_default();
        let of_bins: f64 = f.bins.iter().map(|p| tic(p)).sum();
        frame.extend(record(
            &FRAME,
            &[
                ("FrameId", k as f64 + 1.0),
                ("FrameMethodId", 1.0),
                ("TimeSegmentId", 1.0),
                ("CycleNumber", k as f64 + 1.0),
                ("FragClass", f64::from(f.class)),
                ("FragEnergy", f64::from(f.energy)),
                ("FrameScanTime", f.time),
                ("FrameTic", f.dropped + of_bins),
                ("IsolationStartMz", a),
                ("IsolationMz", t),
                ("IsolationEndMz", z),
                ("MassCalOffset", (72 + 84 * (k % CAL.len())) as f64),
                ("NumTransients", 12.0),
            ],
        ));
    }
    let mut cal = vec![0u8; 72];
    for (a, t0) in CAL {
        cal.extend(10u32.to_le_bytes());
        for v in [a, t0, 0.0, 1e9, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0] {
            cal.extend(f64::to_le_bytes(v));
        }
    }
    let default = "<?xml version=\"1.0\"?><DefaultMassCal><DefaultCalibration DefaultCalibrationID=\"1\"><Step StepNumber=\"1\"><CalibrationFormula>Traditional</CalibrationFormula><Value Number=\"1\">0.0009</Value><Value Number=\"2\">0</Value></Step></DefaultCalibration></DefaultMassCal>";
    // the method records the flight times of a frame in periods of the clock
    let (first, last) = (X0 / DX, X0 / DX + POINTS as f64);
    let method = format!("<?xml version=\"1.0\"?><FrameMethods><FrameMethod FrameMethId=\"1\"><DefMassCalId>1</DefMassCalId><FragEnergy>0</FragEnergy><FragEnergyMode>1</FragEnergyMode><FragOpMode>8</FragOpMode><FrameMsXPeriod>{DX}</FrameMsXPeriod><MinMsBin>{first}</MinMsBin><MaxMsBin>{last}</MaxMsBin><FrameDtPeriod>{PERIOD}</FrameDtPeriod><ImsGateMode>{gate}</ImsGateMode><ImsMuxProcessing>1</ImsMuxProcessing><IonPolarity>1</IonPolarity></FrameMethod></FrameMethods>");
    let m = |n: &str, b: Vec<u8>| (format!("x.d/AcqData/{n}"), b);
    vec![
        m("MSScan.bin", scan),
        m("MSScan.xsd", xsd("ScanRecordType", &SCAN)),
        m("MSProfile.bin", prof),
        m("MSPeak.bin", vec![1; 40]),
        m("IMSFrame.bin", frame),
        m("IMSFrame.xsd", xsd("FrameRecordType", &FRAME)),
        m("IMSFrameMeth.xml", method.into_bytes()),
        m("MSMassCal.bin", cal.clone()),
        // the maker's copy from before a new calibration
        m("MSMassCal[1].bin", cal),
        m("DefaultMassCal.xml", default.into()),
        m(
            "Contents.xml",
            b"<Contents><AcquiredTime>2025-02-03T09:10:11.5+01:00</AcquiredTime></Contents>"
                .to_vec(),
        ),
    ]
}
