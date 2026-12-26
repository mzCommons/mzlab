//! A run of EZChrom Elite (`.dat`) and the text the program exports of it (`.asc`), with invented values: a UV detector and a pressure.

use crate::common::ole::ole;

fn pascal(t: &str) -> Vec<u8> {
    let mut b = vec![t.len() as u8];
    b.extend(t.bytes());
    b
}

/// The counts of each trace, the seconds between two of them and what a count is worth.
const UV: (&[i32], f32, f32) = (&[0, 2000, -1000, 500], 0.5, 0.001);
const PUMP: (&[i32], f32, f32) = (&[150, 151], 1.0, 1.0);

fn stream((v, step, factor): (&[i32], f32, f32)) -> Vec<u8> {
    let mut b = vec![0u8; 20];
    b[4..8].copy_from_slice(&(v.len() as u32).to_le_bytes());
    b.extend(v.iter().flat_map(|v| v.to_le_bytes()));
    b.extend([0; 20]);
    b.extend(step.to_le_bytes());
    b.extend(factor.to_le_bytes());
    b
}

fn told(key: &str, name: &str, unit: &str, (_, step, factor): (&[i32], f32, f32)) -> Vec<u8> {
    let of = [
        pascal(key),
        vec![1, 0, 0, 0],
        pascal(name),
        step.to_le_bytes().to_vec(),
        pascal(unit),
        factor.to_le_bytes().to_vec(),
    ];
    of.concat()
}

/// `spectra` bytes in the stream of the diode array: 56 when there is none.
pub fn dat(spectra: usize) -> Vec<u8> {
    let mut head = vec![0u8; 8];
    head.extend(45_293.75f64.to_le_bytes());
    for t in ["C:\\invented.met", "Invented sample", "3.3.2", "Nobody"] {
        head.extend(pascal(t));
    }
    let names = [
        vec![2, 0, 0, 0],
        told("0", "UV 254 nm", "mAU", UV),
        told("100", "Pump", "bar", PUMP),
    ];
    ole(&[
        ("Chrom Header", head),
        ("Detector Trace Handler", names.concat()),
        ("Detector Data/Detector 100 Trace", stream(PUMP)),
        ("Detector Data/Detector 0 Trace", stream(UV)),
        ("3D Data", vec![0; spectra]),
    ])
}

pub fn asc() -> Vec<u8> {
    let head = [
        "Version:\t3",
        "Maxchannels:\t2",
        "Sample ID:\tInvented sample",
        "Data File:\tC:\\invented.dat",
        "Method:\tC:\\invented.met",
        "User Name:\tNobody",
        "Acquisition Date and Time:\t1/2/2024 6:00:00 PM",
        "Sampling Rate:\t2\t1\tHz",
        "Total Data Points:\t4\t2\tPts.",
        "X Axis Title:\tMinutes\tMinutes",
        "Y Axis Title:\tmAU\tbar",
        "X Axis Multiplier:\t1\t1",
        "Y Axis Multiplier:\t0.001\t1",
    ];
    let mut t = head.join("\r\n") + "\r\n";
    for v in UV.0.iter().chain(PUMP.0) {
        t += &format!("{v}\r\n");
    }
    t.into_bytes()
}
