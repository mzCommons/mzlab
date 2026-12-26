//! `LSS Raw Data` with invented numbers: the signals of the detectors of an LC or a GC, and its status curves (docs/agenti/shimadzu.md).
#![allow(dead_code)]

use super::ole::ole;
use super::shimadzu_pda::{block, Streams};

fn hex(v: f64) -> String {
    v.to_le_bytes().iter().map(|b| format!("{b:02X}")).collect()
}

/// A channel of the list: its type (1 a signal, 2 a status curve), its number and names, the delay and the step in ms, the unit shown and what one of it is.
fn channel(
    status: bool,
    number: u32,
    names: [&str; 2],
    at: (f64, u32),
    unit: (&str, f64),
) -> String {
    let kind = if status { 2 } else { 1 };
    let ([name, more], (delay, step), (unit, one)) = (names, at, unit);
    format!(
        "<DII ID=\"{number}\"><DK>{kind}</DK><CN>{number}</CN><DN>{name}</DN><ADN>{more}</ADN><DLT>{}</DLT><Rate>{step}</Rate><CF>{}</CF><GF>{}</GF>\
<Axis ID=\"0\" DUS=\"2\"><US ID=\"1\"><Unit>raw</Unit><VF>{}</VF></US><US ID=\"2\"><Unit>{unit}</Unit><VF>{}</VF></US></Axis></DII>",
        hex(delay),
        hex(1.0),
        hex(1.0),
        hex(1.0),
        hex(one)
    )
}

/// A block of plain `f64`, the way a GC writes it: its head leaves the values out of the length, and `more` bytes follow.
fn plain(values: &[f64], more: usize) -> Vec<u8> {
    let head = [0x4352u32, 1, values.len() as u32, 24, 0, 0];
    let mut b: Vec<u8> = head.iter().flat_map(|v| v.to_le_bytes()).collect();
    b.extend(values.iter().flat_map(|v| v.to_le_bytes()));
    b.resize(b.len() + more, 7);
    b
}

/// A coded block with the marker byte the instrument leaves before some values.
fn marked(values: &[i64]) -> Vec<u8> {
    let mut b = block(values);
    b.insert(26, 0x82);
    let run = u16::from_le_bytes([b[24], b[25]]) + 1;
    b[24..26].copy_from_slice(&run.to_le_bytes());
    let end = 26 + usize::from(run);
    b[end..end + 2].copy_from_slice(&run.to_le_bytes());
    let size = b.len() as u32;
    b[12..16].copy_from_slice(&size.to_le_bytes());
    b
}

/// The signals of an LC: a UV detector (mAU, counts of 0.001), a channel the run did not use, the pressure of the pump and the oven.
pub fn signals() -> Streams {
    let list = [
        channel(
            false,
            1,
            ["Detector A", "254nm"],
            (0.0, 500),
            ("mAU", 1000.0),
        ),
        channel(false, 2, ["Detector B", ""], (0.0, 500), ("mAU", 1000.0)),
        channel(
            true,
            1,
            ["Pump A Pressure", ""],
            (0.0, 1000),
            ("MPa", 100.0),
        ),
        channel(
            true,
            2,
            ["Oven Temperature", ""],
            (2000.0, 1000),
            ("C", 10.0),
        ),
    ];
    let list = format!("<DIL>{}</DIL>", list.concat());
    vec![
        ("LSS Raw Data/2D Data Item", list.into_bytes()),
        (
            "LSS Raw Data/Chromatogram Ch1",
            marked(&[1000, 250_000, -500, 0]),
        ),
        ("LSS Raw Data/StatusLog Ch1", block(&[1000, 1010, 990])),
        ("LSS Raw Data/StatusLog Ch2", block(&[400, 401])),
    ]
}

/// A run of an LC without a mass spectrometer: the signals, and the matrix of a diode array.
pub fn lcd() -> Vec<u8> {
    ole(&[signals(), super::shimadzu_pda::pda(3)].concat())
}

/// A run of a GC with an FID.
pub fn gcd() -> Vec<u8> {
    let list = channel(false, 1, ["FID1", ""], (0.0, 40), ("uV", 1.0));
    ole(&[
        ("LSS Raw Data/2D Data Item", list.into_bytes()),
        (
            "LSS Raw Data/Chromatogram Ch1",
            plain(&[1.5, 20.25, -3.0], 5),
        ),
    ])
}
