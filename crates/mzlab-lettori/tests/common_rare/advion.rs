//! Writes a `.datx` of an Advion expression CMS (docs/agenti/rare.md) with invented numbers.
use flate2::{write::DeflateEncoder, Compression};
use std::io::Write;

/// Points of a scan.
pub const POINTS: usize = 60;
/// Seconds, and the heights of the points that are not zero: (first point, heights).
pub type Scan = (f64, &'static [(usize, &'static [u32])]);
/// The second scan has equal neighbours (30, 31) and steps of a few counts (1000, 1040, 995 and 7000, 6873), the third is empty, the fourth starts and ends above zero.
pub const SCANS: [Scan; 4] = [
    (0.5, &[(10, &[500, 90_000, 700]), (40, &[33_000_001])]),
    (
        2.5,
        &[
            (9, &[1000, 1040, 995, 20_000]),
            (30, &[2500, 2500]),
            (50, &[7000, 6873]),
        ],
    ),
    (4.5, &[]),
    (6.5, &[(0, &[800]), (59, &[4000])]),
];

pub fn mz(i: usize) -> f64 {
    f64::from(99.5f32 + i as f32 * 0.25)
}

/// All the points of a scan.
pub fn heights(scan: &Scan) -> Vec<f64> {
    let mut y = vec![0.0; POINTS];
    for (from, list) in scan.1 {
        for (i, v) in list.iter().enumerate() {
            y[from + i] = f64::from(*v);
        }
    }
    y
}

/// Numbers of `width` bits, from the least significant bit.
fn pack(list: &[u64], width: usize) -> Vec<u8> {
    let mut out = vec![0u8; (list.len() * width).div_ceil(8)];
    for (i, v) in list.iter().enumerate() {
        for b in (0..width).filter(|b| v >> b & 1 == 1) {
            let bit = i * width + b;
            out[bit / 8] |= 1 << (bit % 8);
        }
    }
    out
}

fn width(list: &[u64]) -> usize {
    let top = list.iter().max().copied().unwrap_or(0);
    64 - top.leading_zeros() as usize
}

/// A scan as the instrument packs it.
fn scan(y: &[f64]) -> Vec<u8> {
    let (mut zero, mut runs, mut values, mut after, mut steps) =
        (vec![], vec![], vec![], vec![], Vec::<u8>::new());
    let mut i = 0;
    while i < y.len() {
        let n = y[i..].iter().take_while(|v| **v == y[i]).count();
        zero.push(u64::from(y[i] == 0.0));
        runs.push(n as u64);
        i += n;
        if y[i - 1] > 0.0 {
            values.push(y[i - 1] as u64);
            let mut few = 0;
            while i < y.len() && y[i] > 0.0 && (y[i] - y[i - 1]).abs() < 128.0 {
                steps.push(((y[i] - y[i - 1]) as i8).cast_unsigned());
                (few, i) = (few + 1, i + 1);
            }
            after.push(few);
        }
    }
    let (a, b) = (width(&runs), width(&values));
    // the bitmap has room for every point
    let mut map = pack(&zero, 1);
    map.resize(y.len().div_ceil(8), 0);
    let mut out = vec![a as u8, b as u8];
    for n in [values.len(), runs.len(), map.len()] {
        out.extend((n as u32).to_le_bytes());
    }
    out.extend(map);
    out.extend(pack(&runs, a));
    out.extend(pack(&values, b));
    out.extend((steps.len() as u32).to_le_bytes());
    out.extend(pack(&after, 4));
    out.extend(steps);
    out
}

/// The list of the scans, each with where it starts and its bytes.
pub fn scans<'a>(all: impl Iterator<Item = (&'a Scan, (usize, usize))>) -> String {
    let mut list = String::from("<?xml version=\"1.0\"?>\r\n<scans version=\"1.1\">\r\n\t<dataType>continuum</dataType>\r\n\t<samplesPerScan>60</samplesPerScan>\r\n\t<date>2020.01.02 03:04:05</date>\r\n\t<softwareVersion>1.2.3</softwareVersion>\r\n\t<hardwareID>CMS-0000-0000</hardwareID>\r\n\t<storeAsFloat>false</storeAsFloat>\r\n");
    for (s, (at, n)) in all {
        let (t, total) = (s.0, heights(s).iter().sum::<f64>());
        list += &format!("<scan><time>{t}</time><index>{at}</index><size>{n}</size><tic>{total}</tic></scan>\r\n");
    }
    list + "</scans>\r\n"
}

/// The files of a run called `run`.
pub fn parts(negative: bool) -> Vec<(&'static str, Vec<u8>)> {
    let packed: Vec<Vec<u8>> = SCANS.iter().map(|s| scan(&heights(s))).collect();
    let mut at = 0;
    let places = packed.iter().map(|b| {
        at += b.len();
        (at - b.len(), b.len())
    });
    let list = scans(SCANS.iter().zip(places));
    let ion = format!("<ionSourceOptimization version=\"1.2\"><negative>{negative}</negative><capillaryTemp>250</capillaryTemp><ionSource xsi:type=\"ApciSource\"><temperature>350</temperature></ionSource><originalLocation>C:\\lab\\x.ion</originalLocation></ionSourceOptimization>");
    let method = "<method version=\"2.0\"><runTime>7</runTime><scanMode xsi:type=\"RangeScanMode\"><start>100.0</start><end>114.0</end></scanMode><analogInputs><input><enabled>false</enabled><name>unused</name></input></analogInputs></method>";
    let tune = "<tuneParameters><detector>1150</detector><calibration><segment><slope>1.5</slope></segment><segment><slope>2.5</slope></segment></calibration></tuneParameters>";
    let meta = "<acquisitionMetadata><segment><startTime>0.0</startTime><ionSourceFile>run.ion</ionSourceFile><tuneParamsFile>run.tune</tuneParamsFile></segment><hardwareType>CMS-L</hardwareType><scanModeIndex>0</scanModeIndex></acquisitionMetadata>";
    let masses = (0..POINTS).flat_map(|i| (mz(i) as f32).to_le_bytes());
    vec![
        ("run/run.method", method.into()),
        ("run/run.ion", ion.into_bytes()),
        ("run/run.tune", tune.into()),
        ("run/run.masses", masses.collect()),
        ("run/run.scans", list.into_bytes()),
        ("run/run.meta", meta.into()),
        ("run/run.spectra", packed.concat()),
    ]
}

/// A zip of deflated files.
pub fn zip(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let (mut out, mut list) = (Vec::new(), Vec::new());
    for (name, b) in files {
        let mut e = DeflateEncoder::new(Vec::new(), Compression::default());
        e.write_all(b).unwrap();
        let packed = e.finish().unwrap();
        let mut head = vec![20, 0, 0, 0, 8, 0, 0, 0, 0, 0];
        head.extend(mzlab_core::zip::crc32(b).to_le_bytes());
        head.extend((packed.len() as u32).to_le_bytes());
        head.extend((b.len() as u32).to_le_bytes());
        head.extend((name.len() as u16).to_le_bytes());
        head.extend([0, 0]);
        let at = out.len() as u32;
        out.extend(b"PK\x03\x04");
        out.extend(&head);
        out.extend(name.as_bytes());
        out.extend(packed);
        list.extend(b"PK\x01\x02\x14\0");
        list.extend(&head);
        list.extend([0; 10]);
        list.extend(at.to_le_bytes());
        list.extend(name.as_bytes());
    }
    let at = out.len() as u32;
    out.extend(&list);
    out.extend(b"PK\x05\x06\0\0\0\0");
    out.extend([(files.len() as u16).to_le_bytes(); 2].concat());
    out.extend((list.len() as u32).to_le_bytes());
    out.extend(at.to_le_bytes());
    out.extend([0, 0]);
    out
}

pub fn datx() -> Vec<u8> {
    zip(&parts(false))
}
