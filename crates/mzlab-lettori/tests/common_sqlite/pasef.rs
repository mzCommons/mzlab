//! A synthetic DDA-PASEF folder (invented numbers, no lab data): MS1 frames and PASEF frames of 12 precursors each, codec 2, for the bench and the tests of the Bruker reader.

use super::V;

const SCANS: u32 = 918;
const PASEF_PER_CYCLE: usize = 10;
const PRECURSORS_PER_FRAME: usize = 12;
/// `IsolationMz` minus `MonoisotopicMz` of every precursor.
pub const ISO_OFFSET: f64 = 0.25;

/// xorshift: the same numbers on every machine.
pub struct Case(pub u64);
impl Case {
    pub fn n(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

/// A codec-2 block: `per_scan[s]` sorted TOF indices with their intensities.
pub fn block(per_scan: &[Vec<(u32, u32)>]) -> Vec<u8> {
    let ns = per_scan.len();
    let mut words: Vec<u32> = vec![0; ns];
    for s in 0..ns.saturating_sub(1) {
        words[s + 1] = 2 * per_scan[s].len() as u32;
    }
    for p in per_scan {
        let mut before = u32::MAX;
        for &(t, y) in p {
            words.push(t.wrapping_sub(before));
            words.push(y);
            before = t;
        }
    }
    let mut planes = Vec::with_capacity(words.len() * 4);
    for k in 0..4 {
        planes.extend(words.iter().map(|w| (w >> (8 * k)) as u8));
    }
    let z =
        ruzstd::encoding::compress_to_vec(&planes[..], ruzstd::encoding::CompressionLevel::Fastest);
    let mut b = ((z.len() + 8) as u32).to_le_bytes().to_vec();
    b.extend((ns as u32).to_le_bytes());
    b.extend(z);
    b
}

/// The peaks of a frame: `n` points spread over the scans `da..a`, TOF indices drawn around a few hundred ion lines.
fn peaks(c: &mut Case, n: usize, windows: &[(u32, u32)]) -> (Vec<Vec<(u32, u32)>>, u64) {
    let mut per_scan: Vec<Vec<(u32, u32)>> = vec![Vec::new(); SCANS as usize];
    for i in 0..n {
        let (a, b) = windows[i % windows.len()];
        let s = a + (c.n() % u64::from(b - a)) as u32;
        let line = (c.n() % 400) as u32 * 1000 + 20_000;
        let t = line + (c.n() % 40) as u32;
        let y = 10 + (c.n() % 500) as u32;
        per_scan[s as usize].push((t, y));
    }
    for p in &mut per_scan {
        p.sort_unstable();
        p.dedup_by_key(|x| x.0);
    }
    let tot = per_scan.iter().map(Vec::len).sum::<usize>() as u64;
    (per_scan, tot)
}

/// The `Frames` row of frame `id`.
fn frame_row(id: i64, ms1: bool, pos: i64, summed: u64, np: u64) -> Vec<V<'static>> {
    vec![
        V::N,
        V::R(0.1 * id as f64),
        V::T("+"),
        V::I(8),
        V::I(if ms1 { 0 } else { 8 }),
        V::I(pos),
        V::I(summed as i64),
        V::I(500),
        V::I(i64::from(SCANS)),
        V::I(np as i64),
        V::I(1),
        V::R(25.0),
        V::R(30.0),
        V::R(100.0),
    ]
}

/// `analysis.tdf`: the rows of the frames, precursors and PASEF windows, one calibration, codec 2, and `extra` rows of `GlobalMetadata`.
/// `tims`: the model of the mobility law; `minus`: the run is in negative mode, as otofControl 6 writes it (see `folder_negative`).
fn database(
    mut frames: Vec<Vec<V<'static>>>,
    prec: Vec<Vec<V<'static>>>,
    mut pasef: Vec<Vec<V<'static>>>,
    extra: &[(&'static str, &'static str)],
    tims: Option<i64>,
    minus: bool,
) -> Vec<u8> {
    let mut cal = vec![vec![
        V::N,
        V::I(1),
        V::R(0.125),
        V::R(18502.75),
        V::R(280.6435408329972),
        V::R(150581.44261048065),
        V::R(0.0),
        V::R(0.0),
        V::R(0.0),
        V::R(25.0),
        V::R(30.0),
        V::R(0.0),
        V::R(0.0),
    ]];
    let mut create_cal = String::from("CREATE TABLE MzCalibration (Id INTEGER PRIMARY KEY, ModelType INTEGER, DigitizerTimebase REAL, DigitizerDelay REAL, C0 REAL, C1 REAL, C2 REAL, C3 REAL, C4 REAL, T1 REAL, T2 REAL, dC1 REAL, dC2 REAL");
    let mut constants = TIMS;
    if minus {
        frames.iter_mut().for_each(|f| f[2] = V::T("-"));
        pasef.iter_mut().for_each(|p| p[6] = V::R(-30.0));
        (constants[2], constants[3]) = (-constants[2], -constants[3]);
        cal[0][1] = V::I(2);
        // a model 2 repeats its first and its third constant
        cal[0][7] = V::R(280.6435408329972);
        cal[0].extend([V::R(MODEL_2.0 .0), V::R(MODEL_2.0 .1), V::I(3)]);
        cal[0].extend(MODEL_2.1.map(V::R));
        create_cal.push_str(", C5, C6, C7, C8, C9, C10, C11, C12");
        cal[0].extend([V::N, V::N]);
    }
    create_cal.push(')');
    let mut meta = vec![vec![V::T("TimsCompressionType"), V::T("2")]];
    meta.extend(extra.iter().map(|(k, v)| vec![V::T(k), V::T(v)]));
    let mut create = String::from("CREATE TABLE Frames (Id INTEGER PRIMARY KEY, Time REAL, Polarity TEXT, ScanMode INTEGER, MsMsType INTEGER, TimsId INTEGER, SummedIntensities INTEGER, MaxIntensity INTEGER, NumScans INTEGER, NumPeaks INTEGER, MzCalibration INTEGER, T1 REAL, T2 REAL, AccumulationTime REAL");
    if tims.is_some() {
        create.push_str(", TimsCalibration INTEGER");
        frames.iter_mut().for_each(|f| f.push(V::I(1)));
    }
    create.push(')');
    let law = tims.map(|m| {
        let mut r = vec![V::N, V::I(m)];
        r.extend(constants.map(V::R));
        r
    });
    let mut tables = vec![
        ("GlobalMetadata", "CREATE TABLE GlobalMetadata (Key TEXT, Value TEXT)", meta),
        ("Frames", create.as_str(), frames),
        ("Precursors", "CREATE TABLE Precursors (Id INTEGER PRIMARY KEY, MonoisotopicMz REAL, LargestPeakMz REAL, Charge INTEGER, Intensity REAL)", prec),
        ("PasefFrameMsMsInfo", "CREATE TABLE PasefFrameMsMsInfo (Frame INTEGER, Precursor INTEGER, ScanNumBegin INTEGER, ScanNumEnd INTEGER, IsolationMz REAL, IsolationWidth REAL, CollisionEnergy REAL)", pasef),
        ("MzCalibration", create_cal.as_str(), cal),
    ];
    if let Some(r) = law {
        tables.push(("TimsCalibration", "CREATE TABLE TimsCalibration (Id INTEGER PRIMARY KEY, ModelType INTEGER, C0 REAL, C1 REAL, C2 REAL, C3 REAL, C4 REAL, C5 REAL, C6 REAL, C7 REAL, C8 REAL, C9 REAL)", vec![r]));
    }
    super::db_rows(&tables)
}

/// `analysis.tdf` and `analysis.tdf_bin` of `cicli` cycles of one MS1 frame (`n1` points) and 10 PASEF frames (`n2` points).
pub fn folder(cycles: usize, n1: usize, n2: usize) -> (Vec<u8>, Vec<u8>) {
    folder_with(cycles, n1, n2, &[])
}

/// Invented constants of a `TimsCalibration` row, `C0`..`C9`: 0.1 V a scan down from 200 V at scan 31, `K0 = 0.01 + 120 / V`.
pub const TIMS: [f64; 10] = [
    1.0, 918.0, 200.0, 108.2, 30.0, 1.0, 0.01, 120.0, 10.0, 2000.0,
];

/// `folder` whose frames name a `TimsCalibration` row of this model with the constants `TIMS`.
pub fn folder_mobility(cycles: usize, n1: usize, n2: usize, model: i64) -> (Vec<u8>, Vec<u8>) {
    build(cycles, n1, n2, &[], Some(model), None, false)
}

/// The m/z range and the coefficients of the model 2 of `folder_negative`.
pub const MODEL_2: ((f64, f64), [f64; 3]) = ((110.0, 1300.0), [0.002, -1e-5, 1e-9]);

/// `folder_mobility` in negative mode, as otofControl 6 writes it: negative voltages and collision energies, and a mass calibration of model 2.
pub fn folder_negative(cycles: usize, n1: usize, n2: usize) -> (Vec<u8>, Vec<u8>) {
    build(cycles, n1, n2, &[], Some(2), None, true)
}

/// `folder` with `extra` rows of `GlobalMetadata` (`AcquisitionSoftware`, ...).
pub fn folder_with(
    cycles: usize,
    n1: usize,
    n2: usize,
    extra: &[(&'static str, &'static str)],
) -> (Vec<u8>, Vec<u8>) {
    build(cycles, n1, n2, extra, None, None, false)
}

/// `folder(1, 200, 100)` whose first MS1 peak has the count `y`.
pub fn folder_strong(y: u32) -> (Vec<u8>, Vec<u8>) {
    build(1, 200, 100, &[], None, Some(y), false)
}

fn build(
    cycles: usize,
    n1: usize,
    n2: usize,
    extra: &[(&'static str, &'static str)],
    tims: Option<i64>,
    strong: Option<u32>,
    minus: bool,
) -> (Vec<u8>, Vec<u8>) {
    let mut c = Case(0x9E37_79B9_7F4A_7C15);
    let mut bin = Vec::new();
    let (mut frames, mut prec, mut pasef) = (Vec::new(), Vec::new(), Vec::new());
    let mut id = 0i64;
    for cycle in 0..cycles {
        for j in 0..=PASEF_PER_CYCLE {
            id += 1;
            let ms1 = j == 0;
            let fin: Vec<(u32, u32)> = if ms1 {
                vec![(0, SCANS)]
            } else {
                (0..PRECURSORS_PER_FRAME)
                    .map(|p| {
                        let a = 20 + p as u32 * 70;
                        (a, a + 30)
                    })
                    .collect()
            };
            let (mut per_scan, np) = peaks(&mut c, if ms1 { n1 } else { n2 }, &fin);
            let first = per_scan.iter_mut().flatten().next();
            if let Some((y, p)) = strong.filter(|_| id == 1).zip(first) {
                p.1 = y;
            }
            let summed: u64 = per_scan.iter().flatten().map(|x| u64::from(x.1)).sum();
            let pos = bin.len() as i64;
            bin.extend(block(&per_scan));
            frames.push(frame_row(id, ms1, pos, summed, np));
            if !ms1 {
                for (p, &(a, b)) in fin.iter().enumerate() {
                    let pid = (cycle * PASEF_PER_CYCLE * PRECURSORS_PER_FRAME
                        + (j - 1) * PRECURSORS_PER_FRAME
                        + p) as i64
                        + 1;
                    let mz = 300.0 + (pid % 900) as f64 * 1.37;
                    prec.push(vec![V::N, V::R(mz), V::R(mz), V::I(2), V::R(1e4)]);
                    pasef.push(vec![
                        V::I(id),
                        V::I(pid),
                        V::I(i64::from(a)),
                        V::I(i64::from(b)),
                        // the window is centred off the monoisotopic ion, as an instrument centres it on the isotope cluster
                        V::R(mz + ISO_OFFSET),
                        V::R(2.0),
                        V::R(30.0),
                    ]);
                }
            }
        }
    }
    (database(frames, prec, pasef, extra, tims, minus), bin)
}
