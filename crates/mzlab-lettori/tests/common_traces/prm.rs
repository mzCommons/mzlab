//! A chromatogram of Clarity (`.prm`) with invented values: two detectors in different units, the spectra of a diode array and a curve of the instrument.

use std::io::Write;

fn text(t: &str) -> Vec<u8> {
    let mut b = vec![0xff, 0xfe, 0xff, t.encode_utf16().count() as u8];
    b.extend(t.encode_utf16().flat_map(u16::to_le_bytes));
    b
}

fn named(name: &str, kind: u8, value: &[u8]) -> Vec<u8> {
    let mut b = vec![name.len() as u8];
    b.extend(name.bytes());
    b.push(kind);
    b.extend(value);
    b
}

fn int(name: &str, v: i32) -> Vec<u8> {
    named(name, 1, &v.to_le_bytes())
}

fn real(name: &str, v: f64) -> Vec<u8> {
    named(name, 2, &v.to_le_bytes())
}

fn say(name: &str, v: &str) -> Vec<u8> {
    named(name, 3, &text(v))
}

fn bytes(name: &str, kind: u8, v: &[u8]) -> Vec<u8> {
    let sized = [&(v.len() as u32).to_le_bytes()[..], v].concat();
    named(name, kind, &sized)
}

fn packed(name: &str, v: &[f32]) -> Vec<u8> {
    let mut z = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    let raw: Vec<u8> = v.iter().flat_map(|v| v.to_le_bytes()).collect();
    z.write_all(&raw).unwrap();
    bytes(name, 5, &z.finish().unwrap())
}

fn array(v: &[f64]) -> Vec<u8> {
    let raw: Vec<u8> = v.iter().flat_map(|v| v.to_le_bytes()).collect();
    bytes("Array", 4, &raw)
}

fn unit(base: &str, factor: f64) -> Vec<u8> {
    let of = [
        int("BaseUnitValid", 1),
        say("BaseUnit", base),
        real("CoefToBase", factor),
    ];
    of.concat()
}

/// The signal of a detector of 120 points a minute.
fn detector(name: &str, v: &[f32]) -> Vec<u8> {
    let of = [
        packed("RAWData6", v),
        int("RAWSize", v.len() as i32),
        real("MinTicks", 120.0),
        say("DetName", name),
    ];
    of.concat()
}

pub const SPECTRA: [f32; 6] = [1.0, 2.0, 3.0, 4.0, 5.5, 6.0];

pub fn prm() -> Vec<u8> {
    let mut b = vec![0u8; 0x100];
    b[..2].copy_from_slice(&[0x5a, 0xa5]);
    let parts = [
        text("Root"),
        say("InstrumentName", "Invented LC"),
        say("Sample", "Invented sample"),
        say("Analyst", "Nobody"),
        named("Date", 6, &45_293.75f64.to_le_bytes()),
        int("Type", 19_716),
        unit("AU", 0.001),
        say("Name", "UV 254"),
        // the unit serves the detectors up to the next one
        say("Name", "UV 280"),
        unit("V", 0.001),
        say("Name", "FLD"),
        int("CountOfDetectors", 2),
        detector("UV 254", &[0.5, 12.0, -0.25]),
        detector("FLD", &[3.0, 4.0]),
        real("WaveFrom", 200.0),
        real("WaveTo", 300.0),
        real("SampleRate", 2.0),
        int("SPoints", 3),
        int("TPoints", 2),
        packed("DataFloat", &SPECTRA),
        text("Time"),
        array(&[0.0, 1.0]),
        text("Signal"),
        array(&[100.0, 110.0]),
        int("BaseUnitValid", 1),
        say("BaseUnit", "Pa"),
        say("AxisName", "Pressure"),
        real("CoefToBase", 100_000.0),
        say("RTFComments", ""),
    ];
    b.extend(parts.concat());
    b
}
