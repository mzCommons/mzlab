//! A Bruker ion-trap run made in the test, with invented numbers: `Analysis.yep` with profiles, lines, MS2 and MS3 (docs/agenti/bruker-yep.md).
#![allow(dead_code)]

use std::io::Write;

/// The number each parameter has in the dictionary of the invented run.
const NAMES: [(&str, bool); 15] = [
    ("iIonNeg", false),
    ("rScanBegin", true),
    ("rScanEnd", true),
    ("iSourceType", false),
    ("rMassAto2", true),
    ("rMassAto3", true),
    ("iTrgChrgAto02", false),
    ("rIslWdthRep", true),
    ("rIsolMass101R", true),
    ("rIsolWidth101R", true),
    ("iOnFrag101R", false),
    ("iEtdSourceOn", false),
    ("iMovAverages", false),
    ("rDryTemp", true),
    ("iTrapMode", false),
];

#[derive(Clone)]
pub struct Scan {
    /// In units of 64 microseconds.
    pub time: u32,
    /// `m/z = step / unit`.
    pub unit: i32,
    pub first: i32,
    pub last: i32,
    /// Step and intensity, or nothing for a spectrum of lines alone.
    pub profile: Vec<(i32, i32)>,
    pub lines: Vec<(f32, f32)>,
    pub precursors: Vec<f32>,
    pub values: Vec<(&'static str, f64)>,
}

impl Scan {
    /// A profile from m/z 100 to 300 in steps of 0.1 with a peak at m/z 200.
    pub fn ms(seconds: u32) -> Scan {
        Scan {
            time: seconds * 15_625,
            unit: 10,
            first: 1000,
            last: 3000,
            profile: vec![
                (1000, 7),
                (1998, 20),
                (1999, 400),
                (2000, 900),
                (2001, 380),
                (3000, 5),
            ],
            lines: vec![(200.0, 900.0)],
            precursors: vec![],
            values: vec![
                ("iIonNeg", 0.0),
                ("rScanBegin", 100.0),
                ("rScanEnd", 300.0),
                ("iSourceType", 0.0),
                ("rDryTemp", 325.5),
                ("iTrapMode", 1.0),
            ],
        }
    }

    pub fn of(seconds: u32, precursors: &[f32], values: &[(&'static str, f64)]) -> Scan {
        let mut s = Scan::ms(seconds);
        s.precursors = precursors.to_vec();
        s.values.extend(values);
        s
    }

    /// The words of the profile: an intensity follows the one before it, a negative number is the step of the next.
    pub fn words(&self) -> Vec<i32> {
        let (mut out, mut at) = (vec![], self.first);
        for &(step, y) in &self.profile {
            if step != at {
                out.push(-step);
            }
            out.push(y);
            at = step + 1;
        }
        if at <= self.last {
            out.push(-(self.last + 1));
        }
        out
    }

    fn sections(&self) -> Vec<u8> {
        let mut b = vec![];
        let mut section = |group: u16, body: Vec<u8>| {
            b.extend((body.len() as u16 + 8).to_le_bytes());
            b.extend(group.to_le_bytes());
            b.extend(0u32.to_le_bytes());
            b.extend(body);
        };
        let mut p = vec![];
        p.extend((self.precursors.len() as u32 + 1).to_le_bytes());
        p.extend((self.precursors.len() as u32).to_le_bytes());
        p.extend(self.precursors.iter().flat_map(|m| m.to_le_bytes()));
        section(10, p);
        let mut v = (self.values.len() as u32).to_le_bytes().to_vec();
        for (name, value) in &self.values {
            let k = NAMES.iter().position(|n| n.0 == *name).unwrap();
            v.extend(number(k).to_le_bytes());
            v.extend(match NAMES[k].1 {
                true => (*value as f32).to_le_bytes(),
                false => (*value as i32).to_le_bytes(),
            });
        }
        section(8, v);
        b
    }

    fn profile_data(&self) -> Vec<u8> {
        let (sections, words) = (self.sections(), self.words());
        let mut head = [0i32; 24];
        head[0] = (96 + sections.len() + 4 * words.len()) as i32;
        head[12] = sections.len() as i32;
        // of the spectrum before the rolling average: the reader takes the totals from the points
        head[17] = 1;
        head[18] = self.unit;
        head[20] = self.first;
        head[21] = self.last;
        head[23] = self.time as i32;
        let mut b: Vec<u8> = head.iter().flat_map(|v| v.to_le_bytes()).collect();
        b.extend(sections);
        b.extend(words.iter().flat_map(|v| v.to_le_bytes()));
        b
    }

    fn line_data(&self) -> Vec<u8> {
        let sections = self.sections();
        let mut head = [0i32; 20];
        head[0] = (80 + sections.len() + 8 * self.lines.len()) as i32;
        head[8] = sections.len() as i32;
        head[9] = self.time as i32;
        let mut b: Vec<u8> = head.iter().flat_map(|v| v.to_le_bytes()).collect();
        b.extend(sections);
        let pairs = self.lines.iter().flat_map(|p| [p.0, p.1]);
        b.extend(pairs.flat_map(f32::to_le_bytes));
        b
    }
}

/// The number of the parameter `k` of `NAMES`.
fn number(k: usize) -> u32 {
    900 + 7 * k as u32
}

fn text(b: &mut Vec<u8>, t: &str) {
    b.extend(0xBFAB_271D_u32.to_le_bytes());
    b.extend((t.chars().count() as u32 + 1).to_le_bytes());
    // Latin-1, one byte for each character
    b.extend(t.chars().map(|c| c as u8));
    b.push(0);
}

fn list(b: &mut Vec<u8>, texts: &[&str]) {
    b.extend(0xBFA0_0003_u32.to_le_bytes());
    b.extend((texts.len() as u32).to_le_bytes());
    for t in texts {
        text(b, t);
    }
}

fn dictionary() -> Vec<u8> {
    let mut b = vec![1, 2, 3, 4, 5];
    for (k, (name, decimal)) in NAMES.iter().enumerate() {
        b.extend(number(k).to_le_bytes());
        b.extend(u32::from(*decimal).to_le_bytes());
        text(&mut b, name);
        let (label, unit) = match *name {
            "rDryTemp" => ("Dry Temp", "\u{f8}C"),
            "iTrapMode" => ("Mass Range Mode", ""),
            _ => ("", ""),
        };
        text(&mut b, label);
        b.extend(0u16.to_le_bytes());
        for t in [unit, "%d", "invented"] {
            text(&mut b, t);
        }
        let words: [&[&str]; 2] = match *name {
            "iTrapMode" => [&["0", "1"], &["Std/Normal", "Ultra Scan"]],
            _ => [&[], &[]],
        };
        list(&mut b, words[0]);
        list(&mut b, words[1]);
    }
    b
}

fn texts(t: &[&str]) -> Vec<u8> {
    let mut b = vec![0u8; 6];
    for t in t {
        text(&mut b, t);
    }
    b
}

/// A block of the file: marker, compressed length, kind and keys, zlib data.
pub fn block(kind: u32, spectrum: u32, part: u32, data: &[u8]) -> Vec<u8> {
    let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::fast());
    z.write_all(data).unwrap();
    let z = z.finish().unwrap();
    let mut b = vec![0xFA, 0x0B, 0xDB, 0xDB];
    let head = [z.len() as u32, 0, kind, 1, 0, 0, 0, 0, spectrum, part, 0];
    b.extend(head.iter().flat_map(|v| v.to_le_bytes()));
    b.extend(z);
    b
}

/// What stands before the spectra: the run, who wrote it, the instrument, the sample, the dictionary.
fn head(device: [&str; 2]) -> Vec<u8> {
    let mut run = texts(&["D:\\Data\\invented.d"]);
    run.extend(0xBFAE_4569_u32.to_le_bytes());
    run.extend([1, 0, 0, 0]);
    // 6.5 s, 5 min, 4 h, 3 February 2031
    run.extend(6500u16.to_le_bytes());
    run.extend([5, 4, 3, 2]);
    run.extend(2031u16.to_le_bytes());
    let mut b = b"Yellop1.1\0".to_vec();
    b.resize(64, 0);
    b.extend(block(0x106, 0, 0, &run));
    let writer = texts(&["trapControl", "9.8.7", "someone", "Invented Lab"]);
    b.extend(block(0x136, 0, 0, &writer));
    b.extend(block(0x113, 0, 0, &texts(&device)));
    b.extend(block(0x115, 0, 0, &texts(&["trap"])));
    b.extend(block(0x125, 0, 0, &texts(&["caf\u{e9} 1"])));
    b.extend(block(0x13B, 0, 1010, &dictionary()));
    b
}

pub fn file_of(device: [&str; 2], scans: &[Scan]) -> Vec<u8> {
    let mut b = head(device);
    for (k, s) in scans.iter().enumerate() {
        let n = k as u32 + 1;
        // the lines come first in the file
        b.extend(block(0x13B, n, 2000, &s.line_data()));
        if !s.profile.is_empty() {
            b.extend(block(0x13B, n, 2010, &s.profile_data()));
        }
        // room between blocks
        b.extend([0; 12]);
    }
    b.extend(block(0x13D, 0, 0, &[0; 40]));
    b
}

pub fn file(scans: &[Scan]) -> Vec<u8> {
    file_of(["HCT invented", "HCT_00042"], scans)
}

/// MS, an MS2 the instrument chose, an MS2 of the method in negative mode, an MS3, lines alone.
pub fn run() -> Vec<Scan> {
    let auto = [
        ("rMassAto2", 250.5),
        ("iTrgChrgAto02", 2.0),
        ("rIslWdthRep", 4.0),
    ];
    let fixed = [
        ("rIsolMass101R", 222.25),
        ("rIsolWidth101R", 3.0),
        ("iOnFrag101R", 1.0),
    ];
    let mut negative = Scan::of(3, &[222.25], &fixed);
    negative.values[0].1 = 1.0;
    let mut third = Scan::of(4, &[250.5, 150.25], &auto);
    third.values.push(("rMassAto3", 150.25));
    let mut lines = Scan::ms(5);
    lines.profile.clear();
    lines.lines = vec![(120.5, 30.0), (200.25, 800.0)];
    vec![
        Scan::ms(1),
        Scan::of(2, &[250.5], &auto),
        negative,
        third,
        lines,
    ]
}

pub fn members(name: &str, yep: Vec<u8>) -> Vec<(String, Vec<u8>)> {
    vec![(format!("{name}/Analysis.yep"), yep)]
}
