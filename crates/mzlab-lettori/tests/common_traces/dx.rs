//! An injection of OpenLab CDS 2 (`.dx`) with invented values: a UV trace, the readings of a pump, its two solvents that never flow, and the spectra of a diode array.

use super::{ch, put, uv, zip};

const ACMD: &str = "<?xml version=\"1.0\" encoding=\"utf-8\"?><ACMD xmlns=\"urn:schemas-agilent-com:acmd20\"><InjectionInfo><Location>P1-A1</Location>\
<SampleName>Invented sample</SampleName><RunDateTime>2024-01-02T10:00:00.5+00:00</RunDateTime><Signals><Signal><ChannelName>DAD1A</ChannelName></Signal></Signals>\
</InjectionInfo></ACMD>";

/// `text` where the heads of the detector files have it: the count of its characters, then those in UTF-16.
fn wide(b: &mut [u8], at: usize, text: &str) {
    let units: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
    b[at] = (units.len() / 2) as u8;
    put(b, at + 1, &units);
}

/// The readings of an instrument: a time (ms) and a value for each, in counts of `factor`.
pub fn readings(says: &str, unit: &str, factor: f64, points: &[(f64, f64)]) -> Vec<u8> {
    let mut b = vec![0u8; 0x1800];
    put(&mut b, 0, b"\x03179");
    put(&mut b, 0x11E, &(1000.0 * points.len() as f32).to_be_bytes());
    put(&mut b, 0x127C, &factor.to_be_bytes());
    wide(&mut b, 0x104C, unit);
    wide(&mut b, 0x1075, says);
    b.extend(
        points
            .iter()
            .flat_map(|(t, y)| [t.to_le_bytes(), y.to_le_bytes()].concat()),
    );
    b
}

/// The files of the zip, `more` of them before what the program says of the injection, which is last.
pub fn run(more: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut trace = ch();
    wide(&mut trace, 0x104C, "mAU");
    wide(&mut trace, 0x1075, "DAD1A,Sig=250,4  Ref=off");
    let still = [(0.0, 0.0), (60_000.0, 0.0)];
    let mut files = vec![
        (
            "0a-01.IT",
            readings(
                "PMP1A,Pressure",
                "bar",
                0.5,
                &[(0.0, 200.0), (30_000.0, 210.0)],
            ),
        ),
        ("0a-02.IT", readings("PMP1C,Solvent C", "%", 1.0, &still)),
        ("0a-03.IT", readings("PMP1D,Solvent D", "%", 1.0, &still)),
        ("0a-04.UV", uv()),
        ("0a-05.CH", trace),
    ];
    files.extend(more.iter().cloned());
    files.push(("[Content_Types].xml", b"<Types/>".to_vec()));
    files.push(("injection.acmd", ACMD.into()));
    zip(&files)
}
