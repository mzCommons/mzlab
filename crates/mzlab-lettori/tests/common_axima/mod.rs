//! A spectrum of an Axima instrument with invented numbers: `.run`, `.raw` and `.cal` (docs/agenti/axima-run.md).
#![allow(dead_code)]

/// Two peaks: the number of their first point and their counts.
pub const PEAKS: [(usize, [u32; 5]); 2] = [(3000, [1, 20, 90, 30, 2]), (9000, [2, 10, 40, 15, 1])];
/// The points of the digitizer.
pub const POINTS: usize = 12000;
/// The ions chosen in turn: the spectrum is MS3.
pub const IONS: [f32; 2] = [812.5, 640.25];

const LOW: [f64; 3] = [1e-5, 0.05, 1.0];
const HIGH: [f64; 3] = [1e-5, 0.0502, 1.0];
/// Where the second curve takes over.
const FROM: f64 = 500.0;

/// The m/z of the point `t`.
pub fn mz(t: usize) -> f64 {
    let at = |[a, b, c]: [f64; 3]| a * (t * t) as f64 + b * t as f64 + c;
    if at(LOW) < FROM {
        at(LOW)
    } else {
        at(HIGH)
    }
}

fn put(b: &mut [u8], at: usize, v: &[u8]) {
    b[at..at + v.len()].copy_from_slice(v);
}

pub fn run() -> Vec<u8> {
    let mut b = vec![0; 0x7000];
    put(&mut b, 0, &1u32.to_le_bytes());
    put(&mut b, 4, &50u32.to_le_bytes());
    put(&mut b, 0x3E2, b"Axima Test");
    put(&mut b, 0x400, &1_577_934_245u32.to_le_bytes());
    put(&mut b, 0x4C3, &(POINTS as u32).to_le_bytes());
    for (k, m) in IONS.iter().chain(&[-1.0; 4]).enumerate() {
        put(&mut b, 0x7BB + 4 * k, &m.to_le_bytes());
    }
    put(&mut b, 0x6B00, b"negative\0");
    let mut out = b"Kratos MALDI Run File 13\r\n<No file path>\r\n2020-01-02 04:04:05\r\n".to_vec();
    out.extend(b);
    out
}

pub fn raw() -> Vec<u8> {
    let (mut out, mut at) = (Vec::new(), 0);
    let mut word = |v: u32| out.extend(v.to_le_bytes());
    for (start, counts) in PEAKS {
        word((start - at) as u32);
        word(1 << 31 | counts.len() as u32);
        counts.into_iter().for_each(&mut word);
        at = start + counts.len();
    }
    word((POINTS - at) as u32);
    word(1 << 31);
    out
}

pub fn cal() -> Vec<u8> {
    let mut b =
        b"Kratos MALDI Mass Calibration File 16\r\n<No file path>\r\n2020-01-02 04:04:05\r\n"
            .to_vec();
    b.extend([1, 0, 0, 0, 0, 0, 0, 0, b'A', b'1', 0]);
    b.extend([3, 2, 0, 0, 0, 4, 0, 0, 0]);
    for [x, y, z] in [LOW, HIGH] {
        for v in [x, y, z, 1.0, 0.0, 0.0, 450.0, FROM, 0.0, 0.0, 1.0, 1000.0] {
            b.extend(v.to_le_bytes());
        }
    }
    b.extend(0u32.to_be_bytes());
    b
}

/// The three files of the set `stem`.
pub fn set(stem: &str) -> Vec<(String, Vec<u8>)> {
    vec![
        (format!("{stem}.run"), run()),
        (format!("{stem}.raw"), raw()),
        (format!("{stem}.cal"), cal()),
    ]
}
