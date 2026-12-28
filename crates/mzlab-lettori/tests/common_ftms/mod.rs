//! An FT-ICR folder with its signal alone (docs/agenti/bruker-ftms.md): ions with invented masses, each a cosine that fades.
#![allow(dead_code)]

use std::f64::consts::PI;

pub const POINTS: usize = 4096;
/// The highest frequency the signal can hold, in Hz.
pub const HIGHEST: f64 = 500_000.0;
/// ML1 and ML2.
pub const MASSES: [f64; 2] = [1.6e8, -40.0];
/// The m/z of the ions, and how strong each is in the first signal.
pub const IONS: [(f64, f64); 2] = [(420.5, 40_000.0), (812.25, 15_000.0)];

/// The frequency of an ion of this m/z.
pub fn hertz(mz: f64) -> f64 {
    MASSES[0] / mz - MASSES[1]
}

/// Signal `k`: the ions grow with it.
pub fn signal(k: usize) -> Vec<i32> {
    let ion = |t: f64, (mz, high): (f64, f64)| {
        high * (1.0 + k as f64) * (-t * 150.0).exp() * (2.0 * PI * hertz(mz) * t).cos()
    };
    let at = |j: usize| j as f64 / (2.0 * HIGHEST);
    let sum = |j| IONS.into_iter().map(|i| ion(at(j), i)).sum::<f64>();
    (0..POINTS).map(|j| sum(j).round() as i32).collect()
}

pub fn ser(count: usize) -> Vec<u8> {
    let all = (0..count).flat_map(signal);
    all.flat_map(i32::to_le_bytes).collect()
}

/// The settings, with the way of detection, the window, `ML3` and more sections.
pub fn method_with(mode: &str, window: &str, third: &str, more: &str) -> Vec<u8> {
    let param = |(name, value): (&str, String)| {
        format!("<param name=\"{name}\"><value>{value}</value></param>")
    };
    let values = [
        ("TD", POINTS.to_string()),
        ("SW_h", HIGHEST.to_string()),
        ("ML1", MASSES[0].to_string()),
        ("ML2", MASSES[1].to_string()),
        ("ML3", third.into()),
        ("Calmet", if third == "0" { "4" } else { "5" }.into()),
        ("MW_low", "330".into()),
        ("MW_high", "1000".into()),
        ("WDW", window.into()),
        ("SSB", "0".into()),
        ("LB", "0".into()),
        ("GB", "0".into()),
    ];
    let values: String = values.into_iter().map(param).collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<method version=\"solariXcontrol 9\">\
         <methodmetadata><primarykey><date>Jan_2_2020 03:04:05.678</date></primarykey></methodmetadata>\
         <paramlist>{values}</paramlist><reportinfo>\
         <section title=\"Acquisition Mass Control\"><param title=\"Detection Mode\" value=\"{mode}\" unit=\"\"/>\
         <param title=\"Data Processing Size (SI)\" value=\"8192\" unit=\"\"/></section>\
         <section title=\"Polarity\"><param title=\"Polarity\" value=\"Negative\" unit=\"\"/></section>\
         <section title=\"API Source\"><param title=\"Source\" value=\"ESI\" unit=\"\"/></section>\
         {more}</reportinfo></method>"
    )
    .into_bytes()
}

pub fn method() -> Vec<u8> {
    method_with("Broadband", "3", "0", "")
}

pub const ISOLATION: &str = "<section title=\"Quadrupole MS/MS\">\
    <param title=\"Q1 Isolate\" value=\"on\" unit=\"\"/><param title=\"Q1 Mass\" value=\"812.2500\" unit=\"m/z\"/>\
    <param title=\"Q1 Isolation Window\" value=\"2.0\" unit=\"m/z\"/><param title=\"Q1 CID\" value=\"on\" unit=\"\"/>\
    <param title=\"Q1 CID Energy\" value=\"15.0\" unit=\"V\"/></section>";

pub fn list(count: usize) -> Vec<u8> {
    let line = |k: usize| {
        let minutes = 0.5 * (k + 1) as f64;
        let (total, top) = (90_000 * (k + 1), 40_000 * (k + 1));
        format!("<scan><count>{}</count><minutes>{minutes}</minutes><tic>{total}</tic><maxpeak>{top}</maxpeak></scan>", k + 1)
    };
    let lines: String = (0..count).map(line).collect();
    format!("<scanlist>{lines}</scanlist>").into_bytes()
}

/// The line of the sequence, in UTF-16 as HyStar writes it.
pub fn sample() -> Vec<u8> {
    let text = "\u{feff}<?xml version=\"1.0\" encoding=\"utf-16\"?><SampleTable>\
        <Sample SampleID=\"Test\"><AnalysisHeader CreationDateTime=\"2020-02-03T04:05:06+01:00\"/></Sample></SampleTable>";
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

/// A folder of `count` signals.
pub fn folder(name: &str, count: usize) -> Vec<(String, Vec<u8>)> {
    let at = |n: &str| format!("{name}/{n}");
    vec![
        (at("ser"), ser(count)),
        (at("scan.xml"), list(count)),
        (at("SampleInfo.xml"), sample()),
        (at("Test.m/apexAcquisition.method"), method()),
    ]
}
