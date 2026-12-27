//! A writer of IONTOF files with invented numbers (docs/agenti/iontof.md): the same three scans as raw run, analysis and data set, and two spectra of an Orbitrap.
#![allow(dead_code)]

use std::io::Write;

/// The mass law of every time-of-flight file here, for channels of 50 ps, and the columns of the image.
pub const SF: f64 = 50_000.0;
pub const K0: f64 = -1000.0;
const SIDE: u32 = 4;
/// The channels that the reader adds in each column, from the settings of `props`.
pub const SHIFT: [i32; 4] = [-8, -3, 3, 8];
const SHOTS: u64 = 16_000;
/// 2020-01-02T03:04:05Z.
const START: f64 = 1_577_934_245.0;

/// The ions of each scan: column, row, channel.
pub const SCANS: [&[(u32, u32, u32)]; 3] = [
    &[
        (0, 0, 90_008),
        (0, 1, 90_008),
        (1, 1, 200_103),
        (2, 3, 89_997),
        (3, 3, 249_992),
    ],
    &[(1, 0, 90_005), (3, 2, 200_092)],
    &[(0, 2, 250_010), (2, 2, 250_001), (2, 3, 300_097)],
];

/// The two spectra of the Orbitrap: channels of its own scale and heights.
pub const LINES: [&[(u32, f64)]; 2] = [
    &[(1000, 2.5), (1001, 10.25), (1002, 3.0), (52_000, 7.125)],
    &[(1001, 4.0), (30_000, -0.5)],
];
pub const LINES_SF: f64 = 8.0e14;
pub const LINES_K0: f64 = 3.2e6;

pub fn line_mz(channel: u32) -> f64 {
    LINES_SF / (LINES_K0 - f64::from(channel)).powi(2)
}

pub enum Item {
    Folder(Vec<(String, u32, Item)>),
    Value(Vec<u8>),
    Packed(Vec<u8>),
    /// A long value the maker does not pack.
    Large(Vec<u8>),
}
use Item::{Folder, Large, Packed, Value};

fn named(name: &str, item: Item) -> (String, u32, Item) {
    (name.into(), 0, item)
}

/// A folder of folders, down to `item`.
fn under(path: &str, item: Item) -> (String, u32, Item) {
    match path.split_once('/') {
        Some((first, rest)) => named(first, Folder(vec![under(rest, item)])),
        None => named(path, item),
    }
}

fn block(out: &mut Vec<u8>, kind: u8, name: &str, id: u32, children: u32, value: &[u8]) {
    let len = value.len() as u32;
    out.push(kind);
    for w in [25, name.len() as u32, id, children, len, len] {
        out.extend(w.to_le_bytes());
    }
    out.extend(name.as_bytes());
    out.extend(value);
}

/// The rows a folder has before it goes on in another block.
const ROWS: usize = 6;

fn put(out: &mut Vec<u8>, name: &str, id: u32, item: &Item) -> u64 {
    let at = out.len() as u64;
    let list = match item {
        Value(v) => {
            block(out, 0, name, id, 0, v);
            return at;
        }
        Large(v) => {
            block(out, 4, name, id, 0, v);
            return at;
        }
        Packed(v) => {
            let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
            z.write_all(v).unwrap();
            block(out, 0x80, name, id, 0, &z.finish().unwrap());
            return at;
        }
        Folder(list) => list,
    };
    // where the block before has the place of this one
    let mut link: Option<usize> = None;
    let parts: Vec<_> = match list.is_empty() {
        true => vec![&list[..]],
        false => list.chunks(ROWS).collect(),
    };
    for part in parts {
        let here = out.len();
        if let Some(l) = link {
            out[l..l + 8].copy_from_slice(&(here as u64).to_le_bytes());
        }
        let names: usize = part.iter().map(|p| p.0.len()).sum();
        let value = vec![0u8; 41 + 33 * part.len() + names];
        let kind = if link.is_some() { 3 } else { 1 };
        block(out, kind, name, id, part.len() as u32, &value);
        let v = here + 25 + name.len();
        link = Some(v + 33);
        let mut text = 41 + 33 * part.len();
        for (r, (n, i, item)) in part.iter().enumerate() {
            let place = put(out, n, *i, item);
            let row = v + 41 + 33 * r + 1;
            for (k, w) in [text as u32, n.len() as u32, *i, 1].iter().enumerate() {
                out[row + 4 * k..row + 4 * k + 4].copy_from_slice(&w.to_le_bytes());
            }
            out[row + 24..row + 32].copy_from_slice(&place.to_le_bytes());
            out[v + text..v + text + n.len()].copy_from_slice(n.as_bytes());
            text += n.len();
        }
    }
    at
}

fn file(root: Vec<(String, u32, Item)>) -> Vec<u8> {
    let mut out = b"ITStrF01".to_vec();
    put(&mut out, "", 0, &Folder(root));
    out
}

fn utf16(s: &str) -> Vec<u8> {
    s.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

fn prop(name: &str, number: f64, text: &str) -> (String, u32, Item) {
    let (n, t) = (utf16(name), utf16(text));
    let mut v = vec![0u8; 16];
    v.extend((n.len() as u32).to_le_bytes());
    v.extend(n);
    v.extend(0u16.to_le_bytes());
    v.extend((number as i64).to_le_bytes());
    v.extend(number.to_le_bytes());
    v.extend((t.len() as u32).to_le_bytes());
    v.extend(t);
    named(name, Value(v))
}

fn props(name: &str, end: bool) -> (String, u32, Item) {
    let time = if end { 4.8 } else { 0.0 };
    named(
        name,
        Folder(vec![
            prop("Software.Version", 7.0, "7.0"),
            prop("Instrument.SN", 0.0, "INV0042"),
            prop("Measurement.Timestamp", START + time, "Thu Jan 02 2020"),
            prop("Measurement.TotalTime", time, "4.80 s"),
            prop("Measurement.CycleTime", 1e-4, "100 us"),
            prop("Registration.TimeResolution", 5e-11, "50 ps"),
            prop("Registration.Raster.Resolution", f64::from(SIDE), "4 x 4"),
            prop("Registration.Raster.FieldOfView", 1e-4, "100 um"),
            prop("Instrument.PrimaryGun.Energy", 1e4, "10000 V"),
            prop("Instrument.PrimaryGun.MassPerCharge", 400.0, "400 amu"),
            prop("Instrument.PrimaryGun.Species", 0.0, "Bi3"),
            prop("Context.MassScale.Polarity", -1.0, "Negative"),
            prop("Context.Storage.File.Name", 0.0, "C:\\data\\invented.itm"),
        ]),
    )
}

fn orbitrap_props(name: &str) -> (String, u32, Item) {
    let scan = "Acquisition.#1.ScanParameters";
    let (n, id, item) = props(name, true);
    let Folder(mut list) = item else {
        unreachable!()
    };
    list.extend([
        prop("Acquisition.NumPhases", 1.0, "1"),
        prop("Acquisition.#1.Polarity", 1.0, "Positive"),
        prop(&format!("{scan}.MSOrder"), 2.0, "2"),
        prop(
            &format!("{scan}.MSMS.IsolationRange.Center"),
            212.5,
            "212.5 u",
        ),
        prop(&format!("{scan}.MSMS.IsolationRange.Width"), 1.0, "1 u"),
        prop(&format!("{scan}.MSMS.CollisionEnergy"), 30.0, "30 eV"),
    ]);
    (n, id, Folder(list))
}

fn real(v: f64) -> Item {
    Value(v.to_le_bytes().to_vec())
}

fn word(v: u32) -> Item {
    Value(v.to_le_bytes().to_vec())
}

fn words(v: impl IntoIterator<Item = u32>) -> Vec<u8> {
    v.into_iter().flat_map(u32::to_le_bytes).collect()
}

fn scale(name: &str, width: f64) -> (String, u32, Item) {
    let parts = vec![
        named("sf", real(SF)),
        named("k0", real(K0)),
        named("channelwidth", real(width)),
    ];
    named(name, Folder(parts))
}

/// The ions of a scan by bin of 100 ps, with the shift of their columns.
fn bins(scan: &[(u32, u32, u32)]) -> Vec<(u32, u32, u32)> {
    let mut v: Vec<_> = scan
        .iter()
        .map(|&(x, y, c)| (c.saturating_add_signed(SHIFT[x as usize]) / 2, x, y))
        .collect();
    v.sort_unstable();
    v
}

const BINS: usize = 151_000;

fn counts(scan: &[(u32, u32, u32)]) -> Vec<u32> {
    let mut v = vec![0; BINS];
    for (b, _, _) in bins(scan) {
        v[b as usize] += 1;
    }
    v
}

fn mark(name: &str, id: usize, item: Item) -> (String, u32, Item) {
    (format!("{name:>4}"), id as u32, item)
}

/// Three scans, and the start of a fourth.
fn raw_marks() -> Vec<(String, u32, Item)> {
    let mut raw = vec![mark("2", 0, Value(Vec::new()))];
    for k in 0..4 {
        raw.push(mark("6", k, word(k as u32)));
        let ns = 400_000_000 + 1_650_000_000 * k as u64;
        raw.push(mark("18", k, Value(ns.to_le_bytes().to_vec())));
        let Some(scan) = SCANS.get(k) else { continue };
        let ions = scan.iter().flat_map(|&(x, y, c)| {
            [
                0xC000_0000 | x,
                0xD000_0000 | y,
                0x4000_0000 | (y * SIDE + x),
                c,
            ]
        });
        // the list of a scan can break anywhere, also between a column and its ions
        let list: Vec<u32> = ions.collect();
        for part in list.chunks(5) {
            raw.push(mark("14", k, Packed(words(part.iter().copied()))));
        }
    }
    raw
}

/// A raw run of three scans, stopped when the fourth was starting.
pub fn itm() -> Vec<u8> {
    file(vec![
        scale("MassScale", 50.0),
        named("rawdata", Folder(raw_marks())),
        props("propstart", false),
        props("propend", true),
    ])
}

/// The analysis of the same run; `scans`: with the spectrum of each scan, as the later versions.
pub fn ita(scans: bool) -> Vec<u8> {
    let all: Vec<_> = SCANS.concat();
    let total = counts(&all).into_iter().map(|n| (n as f32).to_bits());
    let mut array = vec![named("Data", Packed(words(total)))];
    if scans {
        let mut list = Vec::new();
        for (k, scan) in SCANS.iter().enumerate() {
            let head = words([SHOTS as u32, 0, scan.len() as u32, 0, 0, 0, 0, 0, k as u32]);
            list.push(("ScanHeader".into(), k as u32, Value(head)));
            let packed = Packed(words(counts(scan)));
            list.push(("ScanSpectrum".into(), k as u32, packed));
        }
        array.push(named("ScanSpectra", Folder(list)));
    }
    let reduced = vec![
        named("IITFSpecArray", Folder(array)),
        scale("IMassScaleSFK0", 100.0),
    ];
    file(vec![
        under(
            "filterdata/TofCorrection/Spectrum/Reduced Data",
            Folder(reduced),
        ),
        scale("MassScale", 50.0),
        props("propstart", false),
        props("propend", true),
    ])
}

/// The data set of the same run in the later program.
fn tof_set() -> Vec<(String, u32, Item)> {
    let (mut data, mut info) = (Vec::new(), Vec::new());
    let scans: Vec<_> = SCANS.iter().map(|s| bins(s)).collect();
    for block in 0..(BINS as u32).div_ceil(256) {
        let (mut table, mut body) = (Vec::new(), Vec::new());
        let here: Vec<Vec<_>> = scans
            .iter()
            .map(|s| s.iter().filter(|e| e.0 / 256 == block).collect())
            .collect();
        let n = here.iter().filter(|s| !s.is_empty()).count() as u32;
        for (k, scan) in here.iter().enumerate().filter(|s| !s.1.is_empty()) {
            table.extend([k as u32, 8 * n + body.len() as u32]);
            for group in scan.chunk_by(|a, b| a.0 == b.0) {
                body.extend((group[0].0 % 256 + 256 * (group.len() as u32 - 1)).to_le_bytes());
                body.extend(group.iter().flat_map(|e| [e.1 as u8, e.2 as u8]));
            }
        }
        let size = (table.len() * 4 + body.len()) as u32;
        info.extend([data.len() as u32, 0, size, 0, n, 1]);
        data.extend(words(table));
        data.extend(body);
    }
    let shots = SCANS.iter().flat_map(|_| [SHOTS as u32, 0]);
    vec![
        named("sizeX", word(SIDE)),
        named("sizeY", word(SIDE)),
        named("sizeZ", word(SCANS.len() as u32)),
        scale("MassScale", 100.0),
        named("numAnalysisShots", Packed(words(shots))),
        named("SIMSData", Large(data)),
        named("MacroChannelInfo", Packed(words(info))),
        named("propstart", Folder(Vec::new())),
        props("Header", true),
    ]
}

pub fn itmx() -> Vec<u8> {
    let set = Folder(tof_set());
    file(vec![under("CommonDataObjects/SIMSDataSet", set)])
}

/// The views of the later program: one with the total spectrum, one that only refers to another file.
pub fn itax() -> Vec<u8> {
    let all: Vec<_> = SCANS.concat();
    let view = vec![
        under(
            "dataSource/simsDataCache/spectrum/uncorrectedData",
            Packed(words(counts(&all))),
        ),
        named("dataLimits", Folder(vec![scale("MassScale", 100.0)])),
        props("properties", true),
    ];
    views(vec![
        named("{0001}", Folder(view)),
        named("{0002}", Folder(Vec::new())),
    ])
}

fn views(list: Vec<(String, u32, Item)>) -> Vec<u8> {
    file(vec![under(
        "CommonDataObjects/DataViewCollection",
        Folder(list),
    )])
}

/// The analysis of an Orbitrap run: settings alone.
pub fn itax_without_spectra() -> Vec<u8> {
    views(vec![named(
        "{0001}",
        Folder(vec![props("properties", true)]),
    )])
}

fn packet(k: usize, lines: &[(u32, f64)]) -> (String, u32, Item) {
    let mut b = f64::NAN.to_le_bytes().to_vec();
    b.extend(words([k as u32, 0, 0]));
    b.extend(lines.iter().flat_map(|l| line_mz(l.0).to_le_bytes()));
    b.extend(lines.iter().flat_map(|l| l.1.to_le_bytes()));
    mark("64", k, Packed(b))
}

/// The raw run of the Orbitrap: a spectrum comes when the next scan has started.
pub fn orbitrap_itm() -> Vec<u8> {
    let mut raw = Vec::new();
    for k in 0..=LINES.len() {
        let ns = 3_000_000_000 * (k as u64 + 1);
        raw.push(mark("18", k, Value(ns.to_le_bytes().to_vec())));
        raw.push(mark("6", k, word(k as u32)));
        if let Some(lines) = k.checked_sub(1).map(|p| LINES[p]) {
            raw.push(packet(k - 1, lines));
        }
    }
    file(vec![
        scale("MassScale", 50.0),
        named("rawdata", Folder(raw)),
        orbitrap_props("propend"),
    ])
}

/// The spectra of the Orbitrap in the later program, `side` columns in each scan.
fn orbitrap_set(side: u32) -> Vec<(String, u32, Item)> {
    let all: Vec<(u32, f64)> = LINES.concat();
    let mut end = 0;
    let ends = LINES.iter().map(|l| {
        end += l.len() as u32;
        end
    });
    let shots = LINES.iter().flat_map(|_| [SHOTS as u32, 0]);
    vec![
        named("sizeX", word(side)),
        named("sizeY", word(1)),
        named("sizeZ", word(LINES.len() as u32 / side)),
        named("injectionsPerVoxel", word(1)),
        named("massScaleSF", real(LINES_SF)),
        named("massScaleK0", real(LINES_K0)),
        named("VoxelData.AnalysisShots", Value(words(shots))),
        named("RawData-pixelOffsets", Packed(words(ends))),
        named("RawData-massValues", Large(words(all.iter().map(|l| l.0)))),
        named(
            "RawData-intensityValues",
            Large(all.iter().flat_map(|l| l.1.to_le_bytes()).collect()),
        ),
        orbitrap_props("propstart"),
    ]
}

pub fn orbitrap_itmx() -> Vec<u8> {
    let set = Folder(orbitrap_set(1));
    file(vec![under("CommonDataObjects/SIMSDataSet", set)])
}

/// A run with both analysers: the ions of the time of flight, and one Orbitrap spectrum for each of two pixels.
pub fn both_itm() -> Vec<u8> {
    let mut raw = raw_marks();
    for (k, lines) in LINES.iter().enumerate() {
        let head = words([k as u32, 0, 0, k as u32, 0, 0, SHOTS as u32]);
        raw.push(mark("62", k, Value(head)));
        raw.push(packet(k, lines));
    }
    file(vec![
        scale("MassScale", 50.0),
        named("rawdata", Folder(raw)),
        props("propstart", false),
        orbitrap_props("propend"),
    ])
}

pub fn both_itmx() -> Vec<u8> {
    let more = vec![named("{0003}", Folder(orbitrap_set(2)))];
    let objects = vec![
        named("SIMSDataSet", Folder(tof_set())),
        named("AdditionalDatasets", Folder(more)),
    ];
    file(vec![named("CommonDataObjects", Folder(objects))])
}

/// Every file with spectra, by the name it takes.
pub fn all() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("raw.itm", itm()),
        ("scans.ita", ita(true)),
        ("total.ita", ita(false)),
        ("set.itmx", itmx()),
        ("both.itm", both_itm()),
        ("both.itmx", both_itmx()),
        ("view.itax", itax()),
        ("orbitrap.itm", orbitrap_itm()),
        ("orbitrap.itmx", orbitrap_itmx()),
    ]
}
