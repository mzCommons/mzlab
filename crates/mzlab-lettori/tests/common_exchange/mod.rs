//! The small exchange formats with invented numbers: `.spc`, GAML, AnIML, `.mea`, mzDB (docs/agenti/small-formats.md).
//! The crate that includes this module declares `common_sqlite` at its root.
#![allow(dead_code)]

use crate::common_sqlite::{db_rows, V};
use mzlab_core::numpress::plain_base64;

/// The spectra of every run written here.
pub const SCANS: usize = 4;
/// The wavelengths and the rows of every diode array written here.
pub const WAVES: [f64; 3] = [210.0, 220.0, 230.0];
pub const DAD_ROWS: usize = 3;

/// The time of spectrum `k`, in minutes.
pub fn minute(k: usize) -> f64 {
    0.5 * (k + 1) as f64
}

/// The points of spectrum `k`: numbers that 32 bits keep.
pub fn points(k: usize) -> Vec<(f64, f64)> {
    (0..3 + k)
        .map(|i| (100.25 + 50.5 * i as f64, (10 * (i + 1) + k) as f64))
        .collect()
}

pub fn total(k: usize) -> f64 {
    points(k).iter().map(|p| p.1).sum()
}

/// The absorbance of row `k`, one value for each wavelength.
pub fn absorbance(k: usize) -> Vec<f64> {
    (0..WAVES.len())
        .map(|w| 0.25 * (k + 1) as f64 + 0.125 * w as f64)
        .collect()
}

/// Every file, under the name it opens with.
pub fn files() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("run.spc", spc_run()),
        ("array.spc", spc_dad()),
        ("old.spc", spc_old()),
        ("run.gaml", gaml()),
        ("run.animl", animl()),
        ("run.mea", mea()),
        ("run.mzDB", mzdb()),
        ("run.raw", totalchrom()),
    ]
}

fn floats(v: impl IntoIterator<Item = f64>) -> Vec<u8> {
    v.into_iter()
        .flat_map(|v| (v as f32).to_le_bytes())
        .collect()
}

fn put(b: &mut [u8], at: usize, v: &[u8]) {
    b[at..at + v.len()].copy_from_slice(v);
}

/// `.spc`: the header of a file of `subs` sub-files. `axes`: the codes of X, Y and Z.
fn head(flags: u8, points: u32, (first, last): (f64, f64), subs: u32, axes: [u8; 3]) -> Vec<u8> {
    let mut b = vec![0; 512];
    (b[0], b[1], b[3]) = (flags, 0x4B, 0x80);
    put(&mut b, 4, &points.to_le_bytes());
    put(&mut b, 8, &first.to_le_bytes());
    put(&mut b, 16, &last.to_le_bytes());
    put(&mut b, 24, &subs.to_le_bytes());
    put(&mut b, 28, &axes);
    let date: u32 = 2020 << 20 | 1 << 16 | 2 << 11 | 3 << 6 | 4;
    put(&mut b, 32, &date.to_le_bytes());
    put(&mut b, 45, b"MS-9");
    put(&mut b, 88, b"Mix 1");
    b
}

fn sub(number: usize, z: f64, points: usize) -> Vec<u8> {
    let mut b = vec![0; 32];
    b[1] = 0x80;
    put(&mut b, 2, &(number as u16).to_le_bytes());
    put(&mut b, 4, &(z as f32).to_le_bytes());
    put(&mut b, 16, &(points as u32).to_le_bytes());
    b
}

/// A run of mass spectra, each with its own m/z.
pub fn spc_run() -> Vec<u8> {
    let mut b = head(0x44, 1, (100.0, 400.0), SCANS as u32, [9, 4, 5]);
    for k in 0..SCANS {
        let p = points(k);
        b.extend(sub(k, minute(k), p.len()));
        b.extend(floats(p.iter().map(|p| p.0)));
        b.extend(floats(p.iter().map(|p| p.1)));
    }
    b
}

/// A diode array: evenly spaced wavelengths, the time in seconds.
pub fn spc_dad() -> Vec<u8> {
    let mut b = head(
        4,
        WAVES.len() as u32,
        (WAVES[0], WAVES[2]),
        DAD_ROWS as u32,
        [3, 2, 4],
    );
    for k in 0..DAD_ROWS {
        b.extend(sub(k, 60.0 * minute(k), 0));
        b.extend(floats(absorbance(k)));
    }
    b
}

/// One trace over the minutes.
pub fn spc_trace() -> Vec<u8> {
    let mut b = head(0, 5, (0.0, 2.0), 1, [5, 9, 0]);
    b.extend(sub(0, 0.0, 0));
    b.extend(floats([1.0, 2.0, 8.0, 3.0, 1.0]));
    b
}

/// The heights of `spc_old`, at m/z 100, 101 and so on.
pub const OLD: [f64; 6] = [0.0, 3.0, 9.0, 3.0, 0.0, -1.0];

/// The first form of the format: integers with their halves swapped, a shorter header.
pub fn spc_old() -> Vec<u8> {
    let mut b = vec![0; 224];
    b[1] = 0x4D;
    const EXPONENT: i16 = 8;
    put(&mut b, 2, &EXPONENT.to_le_bytes());
    put(&mut b, 4, &floats([OLD.len() as f64, 100.0, 105.0]));
    b[16] = 9;
    put(&mut b, 18, &1995u16.to_le_bytes());
    put(&mut b, 20, &[1, 2, 3, 4]);
    b.extend(sub(0, 0.0, 0));
    for v in OLD {
        let n = (v * 2f64.powi(32 - i32::from(EXPONENT))) as i32;
        let n = n.to_le_bytes();
        b.extend([n[2], n[3], n[0], n[1]]);
    }
    b
}

fn list(v: &[f64]) -> String {
    let n = v.len();
    let text = plain_base64(v);
    format!("<values byteorder=\"INTEL\" format=\"FLOAT64\" numvalues=\"{n}\">{text}</values>")
}

fn split(k: usize) -> (Vec<f64>, Vec<f64>) {
    points(k).into_iter().unzip()
}

fn times(n: usize) -> Vec<f64> {
    (0..n).map(minute).collect()
}

/// GAML: one sample with its spectra, the totals of them, a pump and a diode array.
pub fn gaml() -> Vec<u8> {
    let time = list(&times(SCANS));
    let mut t = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<GAML version=\"1.20\" name=\"run\">\n<experiment name=\"Mix 1\">\n\
         <collectdate>2020-01-02T03:04:05</collectdate>\n<parameter name=\"Operator\">Nobody</parameter>\n\
         <trace name=\"TIC\" technique=\"CHROM\"><Xdata label=\"Time\" units=\"MINUTES\"><link linkref=\"T1\"/>{time}<Ydata label=\"Total\" units=\"UNKNOWN\">{}</Ydata></Xdata></trace>\n\
         <trace name=\"Pump\" technique=\"CHROM\"><Xdata label=\"Time\" units=\"MINUTES\">{time}<Ydata label=\"Signal\" units=\"MILLIVOLTS\">{}</Ydata></Xdata></trace>\n\
         <trace name=\"+ c ESI Full ms\" technique=\"MS\"><coordinates label=\"Time\" linkid=\"T1\" units=\"MINUTES\">{time}</coordinates>\n",
        list(&(0..SCANS).map(total).collect::<Vec<_>>()),
        list(&[5.0, 6.0, 7.0, 6.0]),
    );
    for k in 0..SCANS {
        let (x, y) = split(k);
        t += &format!(
            "<Xdata label=\"Mass\" units=\"MASSCHARGERATIO\">{}<Ydata label=\"Counts\" units=\"UNKNOWN\">{}</Ydata></Xdata>\n",
            list(&x),
            list(&y)
        );
    }
    t += &format!(
        "</trace>\n<trace name=\"PDA\" technique=\"PDA\"><coordinates label=\"Time\" units=\"MINUTES\">{}</coordinates><Xdata label=\"Wavelength\" units=\"NANOMETERS\">{}",
        list(&times(DAD_ROWS)),
        list(&WAVES)
    );
    for k in 0..DAD_ROWS {
        let y = list(&absorbance(k));
        t += &format!("<Ydata label=\"Absorbance\" units=\"ABSORBANCE\">{y}</Ydata>");
    }
    (t + "</Xdata></trace>\n</experiment>\n</GAML>\n").into_bytes()
}

/// GAML of another technique.
pub fn gaml_nmr() -> Vec<u8> {
    let v = list(&[1.0, 2.0]);
    format!(
        "<GAML version=\"1.20\"><experiment name=\"x\"><trace technique=\"NMR\"><Xdata label=\"Shift\" units=\"PPM\">{v}<Ydata units=\"UNKNOWN\">{v}</Ydata></Xdata></trace></experiment></GAML>"
    )
    .into_bytes()
}

fn series(id: &str, name: &str, x: bool, unit: &str, v: &[f64]) -> String {
    let role = if x { "independent" } else { "dependent" };
    let text = plain_base64(v);
    format!("<Series name=\"{name}\" seriesID=\"{id}\" dependency=\"{role}\" seriesType=\"Float64\"><EncodedValueSet>{text}</EncodedValueSet><Unit label=\"{unit}\"/></Series>")
}

/// AnIML: a chromatogram and the spectra taken from it. The last one is the products of an ion.
pub fn animl() -> Vec<u8> {
    let mut t = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<AnIML version=\"0.90\"><SampleSet><Sample name=\"Mix 1\" sampleID=\"S1\"/></SampleSet><ExperimentStepSet>\n\
         <ExperimentStep name=\"LC\" experimentStepID=\"E0\"><Infrastructure>{SAMPLE}<Timestamp>2020-01-02T03:04:05</Timestamp></Infrastructure>\
         <Method><Device><Manufacturer>Nobody</Manufacturer><Name>LC-9</Name></Device></Method>\
         <Result name=\"UV\"><SeriesSet name=\"Trace\" length=\"{SCANS}\">{}{}</SeriesSet></Result></ExperimentStep>\n",
        series("T", "Time", true, "min", &times(SCANS)),
        series("Y", "UV 254", false, "mAU", &[1.0, 4.0, 2.0, 1.0]),
    );
    for k in 0..SCANS {
        let (x, y) = split(k);
        let method = if k + 1 == SCANS { PRODUCTS } else { "" };
        t += &format!(
            "<ExperimentStep name=\"MS {k}\" experimentStepID=\"M{k}\"><Infrastructure>{SAMPLE}<ParentDataPointReferenceSet><ParentDataPointReference seriesID=\"T\"><StartValue><D>{}</D></StartValue></ParentDataPointReference></ParentDataPointReferenceSet></Infrastructure>{method}\
             <Result name=\"MS\"><SeriesSet name=\"Spectrum\" length=\"1\">{}{}</SeriesSet><Category name=\"Scan\"><Parameter name=\"Polarity\" parameterType=\"String\"><S>+</S></Parameter></Category></Result></ExperimentStep>\n",
            minute(k),
            series(&format!("X{k}"), "Mass", true, "m/z", &x),
            series(&format!("I{k}"), "Intensity", false, "counts", &y),
        );
    }
    (t + "</ExperimentStepSet></AnIML>\n").into_bytes()
}

/// The ion whose products are the last spectrum of `animl`.
pub const ION: f64 = 300.5;
const SAMPLE: &str = "<SampleReferenceSet><SampleReference sampleID=\"S1\" role=\"Test Sample\"/></SampleReferenceSet>";
const PRODUCTS: &str = "<Method><Category name=\"MS\"><Parameter name=\"MSn Stages\" parameterType=\"Int32\"><I>2</I></Parameter><Category name=\"MSMS\"><Parameter name=\"Precursor Mass\" parameterType=\"Float64\"><D>300.5</D></Parameter></Category></Category></Method>";

/// The rows of `mea`: the reactant ions at the third drift time, a compound at the fifth.
pub const DRIFT: [[i16; 6]; 5] = [
    [0, 5, 100, 5, 0, -1],
    [0, 5, 90, 5, 10, 0],
    [0, 5, 60, 5, 120, 0],
    [0, 5, 90, 5, 10, 0],
    [0, 5, 100, 5, 0, 0],
];

/// `.mea`: rows every 3 s (5 pulses and one to store them, 500 ms apart).
pub fn mea() -> Vec<u8> {
    let mut b = format!(
        "Chunk averages = 5\nChunk sample count = {}\nChunk sample rate = 150 [kHz]\nChunk trigger repetition = 500 [ms]\nChunks count = {}\n\
         Machine type = \"GC-IMS 9\"\nSample = \"Mix 1\"\nTimestamp = \"2020-01-02T03:04:05\"\nFlow Epc 1 = 10 20 30 [ml/min]\nFlow record interval = 6 [s]\n\
         Pressure Ambient = 101000 102000 [kPa*1000]\nPressure record interval = 6 [s]\n",
        DRIFT[0].len(),
        DRIFT.len()
    )
    .into_bytes();
    b.push(0);
    b.extend(DRIFT.iter().flatten().flat_map(|v| v.to_le_bytes()));
    b
}

/// The points of `totalchrom`, 25 for each second.
pub const FID: [i32; 6] = [1000, 1010, 5000, 9000, 1010, -20];

/// `.raw` of TotalChrom: head, points, method; big-endian.
pub fn totalchrom() -> Vec<u8> {
    let zeros = |n: usize| vec![0; 4 * n];
    let text = |t: &str| {
        let mut b = (t.len() as u32).to_be_bytes().to_vec();
        b.extend(t.bytes());
        b.resize(4 + t.len().next_multiple_of(4), 0);
        b
    };
    let count = (FID.len() as u32).to_be_bytes().to_vec();
    // 2 January 2020, 03:04:05
    let moment = vec![0, 0, 0, 0, 1, 0, 7, 228, 1, 5, 4, 3];
    let user = [text("lab"), text("station 1"), moment.clone()].concat();
    // the length of the run goes through 32 bits
    let minutes = f64::from((FID.len() as f64 / 25.0 / 60.0) as f32);
    let head = [
        b"PENX".to_vec(),
        zeros(6),
        text("a1"),
        text("b2"),
        user.clone(),
        user.clone(),
        zeros(7),
        moment,
        zeros(1),
        text("lab"),
        text("C:\\runs\\day.seq"),
        zeros(1),
        text("BUILT-IN"),
        zeros(3),
        minutes.to_be_bytes().to_vec(),
        zeros(1),
        text("None"),
        zeros(1),
        1f64.to_be_bytes().to_vec(),
        zeros(1),
        count.clone(),
        zeros(2),
        text("A"),
        zeros(5),
        text("007"),
        text("C:\\runs\\run.raw"),
        text("C:\\runs\\run"),
        zeros(2),
        text("C:\\runs\\oven.mth").repeat(4),
        text("Default").repeat(2),
        zeros(20),
        count,
    ];
    let method = [
        user.repeat(2),
        zeros(1),
        text(""),
        text("Mix 1 by FID"),
        zeros(2),
        text("Column 30 m"),
        zeros(3),
        zeros(6),
        zeros(5),
        text("GC 500"),
    ];
    let points = FID.iter().flat_map(|v| v.to_be_bytes()).collect();
    [head.concat(), points, method.concat()].concat()
}

/// The five blocks of points of `mzdb`: two slices of m/z, the first two spectra together.
fn mzdb_blocks() -> [Vec<u8>; 5] {
    let block = |ids: &[usize], range: std::ops::Range<f64>| {
        let mut b = Vec::new();
        for &k in ids {
            let inside: Vec<_> = points(k)
                .into_iter()
                .filter(|p| range.contains(&p.0))
                .collect();
            b.extend((k as u32 + 1).to_le_bytes());
            b.extend((inside.len() as u32).to_le_bytes());
            for (x, y) in inside {
                b.extend(x.to_le_bytes());
                b.extend((y as f32).to_le_bytes());
            }
        }
        b
    };
    [
        block(&[0, 1], 0.0..180.0),
        block(&[0, 1], 180.0..1e4),
        block(&[2], 0.0..180.0),
        block(&[2], 180.0..1e4),
        block(&[3], 0.0..1e4),
    ]
}

/// The analyzer of an mzDB under the name its term had when the converters were written.
const OLD_ANALYZER: &str = "<componentList count=\"1\"><analyzer order=\"2\"><cvParams><cvParam cvRef=\"MS\" accession=\"MS:1000079\" name=\"fourier transform ion cyclotron resonance mass spectrometer\" value=\"\"/></cvParams></analyzer></componentList>";

/// mzDB: MS1 spectra in two slices of m/z, the first two spectra in the same blocks; the last spectrum is MS2, in a block of its own.
pub fn mzdb() -> Vec<u8> {
    mzdb_with(None, None)
}

/// `mzdb` without one of its five blocks, or with one spectrum naming an encoding the file does not have.
pub fn mzdb_with(without: Option<usize>, unencoded: Option<usize>) -> Vec<u8> {
    let real = |v: f64| V::R(v);
    let terms = "<cvParams><cvParam cvRef=\"MS\" accession=\"MS:1000130\" name=\"positive scan\" value=\"\"/></cvParams>";
    let lists: Vec<String> = (0..SCANS)
        .map(|k| {
            let t = minute(k);
            format!("<scanList count=\"1\"><scan><cvParam cvRef=\"MS\" accession=\"MS:1000016\" name=\"scan start time\" value=\"{t}\" unitCvRef=\"UO\" unitAccession=\"UO:0000031\" unitName=\"minute\"/></scan></scanList>")
        })
        .collect();
    let level = |k: usize| if k + 1 == SCANS { 2 } else { 1 };
    let spectra = (0..SCANS).map(|k| {
        let p = points(k);
        let ion = if level(k) == 2 { real(ION) } else { V::N };
        vec![
            V::N,
            real(60.0 * minute(k)),
            V::I(level(k)),
            V::T(terms),
            V::T(&lists[k]),
            ion,
            real(total(k)),
            real(p.iter().map(|p| p.1).fold(0.0, f64::max)),
            V::I(if unencoded == Some(k) { 123 } else { 1 }),
            V::I(p.len() as i64),
        ]
    });
    let blocks = mzdb_blocks();
    db_rows(&[
        (
            "data_encoding",
            "CREATE TABLE data_encoding (id INTEGER PRIMARY KEY, mode TEXT, compression TEXT, byte_order TEXT, mz_precision INTEGER, intensity_precision INTEGER)",
            vec![vec![V::N, V::T("centroided"), V::T("none"), V::T("little_endian"), V::I(64), V::I(32)]],
        ),
        (
            "run",
            "CREATE TABLE run (id INTEGER PRIMARY KEY, name TEXT, start_timestamp TEXT)",
            vec![vec![V::N, V::T("run"), V::T("2020-01-02T03:04:05")]],
        ),
        (
            "sample",
            "CREATE TABLE sample (id INTEGER PRIMARY KEY, name TEXT)",
            vec![vec![V::N, V::T("Mix 1")]],
        ),
        (
            "instrument_configuration",
            "CREATE TABLE instrument_configuration (id INTEGER PRIMARY KEY, component_list TEXT)",
            vec![vec![V::N, V::T(OLD_ANALYZER)]],
        ),
        (
            "spectrum",
            "CREATE TABLE spectrum (id INTEGER PRIMARY KEY, time REAL, ms_level INTEGER, param_tree TEXT, scan_list TEXT, main_precursor_mz REAL, tic REAL, base_peak_intensity REAL, data_encoding_id INTEGER, data_points_count INTEGER)",
            spectra.collect(),
        ),
        (
            "bounding_box",
            "CREATE TABLE bounding_box (id INTEGER PRIMARY KEY, data BLOB)",
            blocks
                .iter()
                .enumerate()
                .filter(|(n, _)| without != Some(*n))
                .map(|(_, b)| vec![V::N, V::B(b)])
                .collect(),
        ),
    ])
}
