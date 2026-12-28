//! Files of chromatograms without mass spectra, built as docs/agenti/traces.md, bruker.md and shimadzu.md say. Every value is invented.
#![allow(dead_code)]

fn put(b: &mut [u8], at: usize, v: &[u8]) {
    b[at..at + v.len()].copy_from_slice(v);
}

// --- HyStar: `.unt` and `.u2` ---

const MAGIC: &[u8] = b"#BFALCCHROM#\0";
/// The bytes of a run without points.
pub const UNT_HEAD: usize = 0x45c8;
pub const U2_HEAD: usize = 0x1c00;

fn unt_block(b: &mut Vec<u8>, id: u16, rate: f64, values: &[f32]) {
    b.extend(values.iter().flat_map(|v| v.to_le_bytes()));
    // the bytes after the number of the block are not zero in the real files
    b.extend((0x7fff_0000 | u32::from(id)).to_le_bytes());
    b.extend(1u32.to_le_bytes());
    b.extend(rate.to_le_bytes());
    b.extend(0u32.to_le_bytes());
    b.extend((values.len() as u32).to_le_bytes());
    b.extend(1f64.to_le_bytes());
    b.extend((-1f64).to_le_bytes());
}

/// A `.unt` with a UV trace of 254 nm, one of the mass spectrometer and a pump whose program sets 0.3 mL/min and which writes `flow`.
pub fn unt(flow: f32) -> Vec<u8> {
    let mut b = unt_head();
    unt_block(&mut b, 0x10, 200.0, &[0.1, 0.2]);
    unt_block(&mut b, 0x04, 200.0, &[7.0, 8.0]);
    unt_block(&mut b, 0x40, 200.0, &[0.0, 0.5, 1.0]);
    unt_block(&mut b, 0x80, 200.0, &[1.5, 20.0, -2.5]);
    // a channel of the method that measured nothing: it is no trace
    unt_block(&mut b, 0x40, 0.0, &[0.0]);
    unt_block(&mut b, 0x80, 0.0, &[0.0]);
    // each answer of the pump comes twice
    let times = [0.25, 0.25, 0.75, 0.75];
    for (id, y) in [
        (0x102, [100.0, 100.0, 110.0, 110.0]),
        (0x105, [flow; 4]),
        (0x106, [90.0, 90.0, 10.0, 10.0]),
        (0x107, [10.0, 10.0, 90.0, 90.0]),
    ] {
        unt_block(&mut b, 0x101, 1000.0, &times);
        unt_block(&mut b, id, 1000.0, &y);
    }
    b
}

/// The header alone: a run without points.
pub fn unt_head() -> Vec<u8> {
    let mut b = vec![0u8; UNT_HEAD];
    put(&mut b, 0, MAGIC);
    put(&mut b, 0xc60, b"Invented detector");
    let channels = [(3u32, "BPC,All"), (1, "254.000000"), (1, "999")];
    for (k, (kind, name)) in channels.into_iter().enumerate() {
        let at = 0x1ed0 + 584 * k;
        put(&mut b, at, &kind.to_le_bytes());
        put(&mut b, at + 0x20, name.as_bytes());
    }
    // the program of the pump: a row of %B, one of the flow
    put(&mut b, 0x3490, &2u32.to_le_bytes());
    put(&mut b, 0x37b8, &1u32.to_le_bytes());
    put(&mut b, 0x37bc, &2u32.to_le_bytes());
    put(&mut b, 0x3940 + 8, &90f64.to_le_bytes());
    put(&mut b, 0x3940 + 40, &0.3f64.to_le_bytes());
    b
}

/// Wavelengths of the `.u2`, nm, and its spectra in mAU: a step from one value to the next is a count of 0.01.
pub const U2_NM: [f32; 4] = [200.0, 250.5, 300.0, 400.0];
pub const U2_ROWS: [[f32; 4]; 3] = [
    [1.0, 0.5, 0.25, 0.0],
    [400.0, 120.0, 60.0, -1.5],
    [2.0, 1.0, 0.5, 0.25],
];

pub fn u2() -> Vec<u8> {
    // room for more values than there are wavelengths, as in the real files
    let room = U2_NM.len() + 2;
    let mut b = vec![0u8; 0x4700];
    put(&mut b, 0, MAGIC);
    put(&mut b, 0x24, &(room as u32).to_le_bytes());
    put(&mut b, 0x40, b"mAU\0");
    put(&mut b, 0x154, &(U2_ROWS.len() as u32).to_le_bytes());
    put(&mut b, 0x1cc, b"Invented detector");
    for (k, w) in U2_NM.iter().enumerate() {
        put(&mut b, 0x700 + 4 * k, &w.to_le_bytes());
    }
    for (k, row) in U2_ROWS.iter().enumerate() {
        let count: Vec<i32> = row.iter().map(|y| (y * 100.0).round() as i32).collect();
        b.extend((60_000 * (k as u32 + 1)).to_le_bytes());
        b.extend((2 + 4 + 2 * (room as u16 - 1)).to_le_bytes());
        b.extend(count[0].to_le_bytes());
        for w in count.windows(2) {
            b.extend(((w[0] - w[1]) as i16).to_le_bytes());
        }
        b.extend([0; 4]);
    }
    b
}

/// The `.u2` HyStar writes beside a run without a diode array.
pub fn u2_empty() -> Vec<u8> {
    let mut b = vec![0u8; U2_HEAD];
    put(&mut b, 0, MAGIC);
    b
}

// --- Empower: `.arw` ---

/// A trace, its lines ended by CR as Empower writes them.
pub fn arw() -> Vec<u8> {
    let lines = [
        "\"SampleName\"\t\"Channel\"\t\"Sample Set Name\"",
        "\"Invented 1\"\t\"2998 Ch1 280nm@4.8nm\"\t\"Set A\"",
        "0\t0.001",
        "0.5\t0.25",
        "1\t-0.002",
        "",
    ];
    lines.join("\r").into_bytes()
}

/// The matrix of a diode array, with a Latin-1 byte in its head.
pub fn arw_matrix() -> Vec<u8> {
    let mut b =
        b"\"Scale to \xb5V\"\t\"Det. Units\"\t\"Channel\"\r1.0\t\"AU\"\t\"2998\"\r".to_vec();
    let lines = [
        "Wavelength\t  210.5\t250\t300.25",
        "Time",
        "0\t  0.001\t0.002\t0.003",
        "0.5\t  0.5\t0.25\t0.125",
        "",
    ];
    b.extend(lines.join("\r").bytes());
    b
}

pub mod cmbx;
pub use cmbx::{cmbx, cmbx_with, thermo, zip};
pub mod dx;
pub mod ezchrom;
pub mod prm;
pub mod read;
pub mod unicorn;

// --- ChemStation: `.ch` and `.uv` ---

/// A trace of version 179: `f64` counts of 1 pA, a point each half second.
pub fn ch() -> Vec<u8> {
    let mut b = vec![0u8; 0x1800];
    put(&mut b, 0, b"\x03179");
    put(&mut b, 0x11E, &1000f32.to_be_bytes());
    put(&mut b, 0x101A, &1u16.to_be_bytes());
    put(&mut b, 0x101C, &2u16.to_be_bytes());
    put(&mut b, 0x104C, b"\x02p\0A\0");
    put(&mut b, 0x127C, &1f64.to_be_bytes());
    b.extend([3f64, 4.5, -1.0].iter().flat_map(|v| v.to_le_bytes()));
    b
}

/// Two spectra of a diode array at 210 and 212 nm, version 131, in counts of 1 mAU.
pub fn uv() -> Vec<u8> {
    let mut b = vec![0u8; 0x1000];
    put(&mut b, 0, b"\x03131");
    put(&mut b, 0x116, &2u32.to_be_bytes());
    put(&mut b, 0xC0D, &1f64.to_be_bytes());
    for (ms, y) in [(30_000u32, [7i16, -2]), (90_000, [9, 1])] {
        b.extend([67, 0, 26, 0]);
        b.extend(ms.to_le_bytes());
        b.extend([4200u16, 4240, 40].iter().flat_map(|w| w.to_le_bytes()));
        b.extend([0; 8]);
        b.extend(y.iter().flat_map(|v| v.to_le_bytes()));
    }
    b
}

/// Every run of this module and of one file, by its name.
pub fn files() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("trace.arw", arw()),
        ("matrix.arw", arw_matrix()),
        ("backup.cmbx", cmbx()),
        ("masses.cmbx", cmbx_with(&thermo())),
        ("traces.unt", unt(0.3)),
        ("spectra.u2", u2()),
        ("FID1A.ch", ch()),
        ("dad1.uv", uv()),
        ("injection.dx", dx::run(&[])),
        ("clarity.prm", prm::prm()),
        ("elite.dat", ezchrom::dat(56)),
        ("elite.dat.asc", ezchrom::asc()),
        ("akta.res", unicorn::res()),
        ("akta 7.Result", unicorn::export()),
    ]
}
