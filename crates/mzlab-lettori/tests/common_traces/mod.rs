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

// --- Chromeleon: `.cmbx` ---

fn varint(mut v: u64, out: &mut Vec<u8>) {
    while v >= 0x80 {
        out.push(v as u8 | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

fn field(n: u64, v: &[u8]) -> Vec<u8> {
    let mut b = Vec::new();
    varint(n << 3 | 2, &mut b);
    varint(v.len() as u64, &mut b);
    b.extend(v);
    b
}

fn whole(n: u64, v: u64) -> Vec<u8> {
    let mut b = Vec::new();
    varint(n << 3, &mut b);
    varint(v, &mut b);
    b
}

fn real(n: u64, v: f64) -> Vec<u8> {
    let mut b = Vec::new();
    varint(n << 3 | 1, &mut b);
    b.extend(v.to_le_bytes());
    b
}

/// The header of an item: its type, its id, that of its parent.
fn header(kind: &str, id: u8, parent: u8) -> Vec<u8> {
    let parts = [
        field(3, &field(3, kind.as_bytes())),
        field(5, &[id; 18]),
        field(6, &[parent; 18]),
    ];
    parts.concat()
}

/// A whole number of a section: the sign in bit 6 of the first byte, six bits there and seven in each other.
fn signed(minus: bool, v: u64, out: &mut Vec<u8>) {
    let more = |v: u64| if v > 0 { 0x80 } else { 0 };
    let sign = if minus { 0x40 } else { 0 };
    let mut rest = v >> 6;
    out.push((v & 0x3f) as u8 | sign | more(rest));
    while rest > 0 {
        let b = (rest & 0x7f) as u8;
        rest >>= 7;
        out.push(b | more(rest));
    }
}

fn section(tag: &[u8; 8], body: &[u8]) -> Vec<u8> {
    let mut b = tag.to_vec();
    b.extend((16 + body.len() as u64).to_le_bytes());
    b.extend(body);
    b
}

/// Pairs of time and value, in a stored chunk of LZMA2.
fn packed(points: &[(f64, f64)]) -> Vec<u8> {
    let raw: Vec<u8> = (points.iter())
        .flat_map(|(t, y)| [t.to_le_bytes(), y.to_le_bytes()].concat())
        .collect();
    let mut b = Vec::new();
    for v in [1, 0, raw.len() as u64, raw.len() as u64 + 4] {
        signed(false, v, &mut b);
    }
    b.extend([8, 1]);
    b.extend((raw.len() as u16 - 1).to_be_bytes());
    b.extend(raw);
    b.push(0);
    section(b"PtsDDCmp", &b)
}

/// Whole numbers `v` of 1/100, 120 a minute from `first`.
fn steps(first: f64, v: &[i64]) -> Vec<u8> {
    along(first, (1, 120), v)
}

/// Whole numbers `v` of 1/100 from `first`, each the ratio `step` after the one before.
fn along(first: f64, step: (u64, u64), v: &[i64]) -> Vec<u8> {
    let mut b = first.to_le_bytes().to_vec();
    for n in [step.0, step.1, 1, 100] {
        signed(false, n, &mut b);
    }
    let mut last = 0;
    for x in v {
        signed(*x < last, (x - last).unsigned_abs(), &mut b);
        last = *x;
    }
    signed(true, 0, &mut b);
    section(b"PtsLDiff", &b)
}

/// Values `v` of 1/100, 4 a minute from zero, as the changes of the step between them.
fn changes(v: &[i64]) -> Vec<u8> {
    const QUARTER: i64 = 15_000_000_000;
    let mut b = [6e10f64.to_le_bytes(), 100f64.to_le_bytes()].concat();
    let mut put = |v: i64| signed(v < 0, v.unsigned_abs(), &mut b);
    let (mut last, mut step) = ((0, 0), (0, 0));
    for (k, y) in v.iter().enumerate() {
        let now = (k as i64 * QUARTER, *y);
        let to = (now.0 - last.0, now.1 - last.1);
        put(to.0 - step.0);
        put(to.1 - step.1);
        // the first pair is the point, not a step
        step = if k == 0 { (0, 0) } else { to };
        last = now;
    }
    signed(true, 0, &mut b);
    section(b"PtsLL2Df", &b)
}

/// A spectrum of a diode array: values `v` of 1/100 every 1.2 nm from `nm`.
pub fn spectrum(time: f64, nm: f64, v: &[i64]) -> Vec<u8> {
    let head = section(b"RawSpHdr", &[1; 30]);
    let one = [head, along(nm, (12, 10), v)].concat();
    let size = (one.len() as u32).to_le_bytes();
    [&time.to_le_bytes()[..], &size, &one].concat()
}

fn spectra(all: &[Vec<u8>]) -> Vec<u8> {
    let head = [1, 0, all.len() as u32, 8].map(u32::to_le_bytes).concat();
    [&b"3DRawSpc"[..], &head, &all.concat()].concat()
}

fn crc32(b: &[u8]) -> u32 {
    let one = |mut c: u32| {
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xedb8_8320 ^ c >> 1
            } else {
                c >> 1
            };
        }
        c
    };
    !b.iter()
        .fold(!0, |c, x| one((c ^ u32::from(*x)) & 0xff) ^ c >> 8)
}

/// A zip of stored files.
fn zip(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let (mut out, mut list) = (Vec::new(), Vec::new());
    for (name, b) in files {
        let at = out.len() as u32;
        let mut h = vec![20, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        h.extend(crc32(b).to_le_bytes());
        h.extend((b.len() as u32).to_le_bytes());
        h.extend((b.len() as u32).to_le_bytes());
        h.extend((name.len() as u16).to_le_bytes());
        h.extend([0; 2]);
        out.extend(b"PK\x03\x04");
        out.extend(&h);
        out.extend(name.bytes());
        out.extend(b);
        list.extend(b"PK\x01\x02\x14\0");
        list.extend(&h);
        list.extend([0; 10]);
        list.extend(at.to_le_bytes());
        list.extend(name.bytes());
    }
    let (n, at) = ((files.len() as u16).to_le_bytes(), out.len() as u32);
    out.extend(&list);
    out.extend(b"PK\x05\x06\0\0\0\0");
    out.extend([n, n].concat());
    out.extend((list.len() as u32).to_le_bytes());
    out.extend(at.to_le_bytes());
    out.extend([0, 0]);
    out
}

/// One channel of the backup.
fn signal(name: &str, raw: &str, unit: &str, quantity: &str, points: u64) -> Vec<u8> {
    signal_at("", name, raw, [unit, quantity], points)
}

/// One channel of a wavelength (`WVL:254 nm`).
fn signal_at(nm: &str, name: &str, raw: &str, [unit, quantity]: [&str; 2], points: u64) -> Vec<u8> {
    let axis = [
        real(1, 0.0),
        field(3, unit.as_bytes()),
        field(4, quantity.as_bytes()),
    ];
    let about = [
        whole(4, points),
        field(6, &axis.concat()),
        field(7, nm.as_bytes()),
    ];
    let about = about.concat();
    let data = [field(3, &about), field(6, raw.as_bytes())].concat();
    [field(5, &data), field(28, name.as_bytes())].concat()
}

/// A field of spectra of the backup.
fn array(name: &str, raw: &str) -> Vec<u8> {
    let axis = field(7, &[field(3, b"mAU"), field(4, b"Absorbance")].concat());
    let data = [field(4, &axis), field(6, raw.as_bytes())].concat();
    [field(5, &data), field(28, name.as_bytes())].concat()
}

/// One injection of the backup.
fn injection(name: &str, position: &str, time: &str) -> Vec<u8> {
    let about = [
        field(3, &field(3, b"Unknown")),
        field(5, position.as_bytes()),
        real(6, 2.5),
        field(7, &field(1, time.as_bytes())),
    ];
    let method = [whole(1, 1), field(2, &field(5, b"Method A"))].concat();
    let parts = [
        field(19, &about.concat()),
        field(28, name.as_bytes()),
        field(40, &method),
    ];
    parts.concat()
}

fn raw_id(k: u32) -> String {
    format!("2024\\01\\02\\10111200{k}.raw")
}

/// The `.cmd` of [`cmbx`].
fn sequence() -> Vec<u8> {
    let id = raw_id;
    let run = [field(2, b"LC_1"), field(3, b"PC-NAME")].concat();
    let sequence = [field(21, &run), field(28, b"Invented sequence")].concat();
    let items = [
        (header("Sequence", 1, 0), sequence),
        (
            header("Injection", 2, 1),
            injection("Sample B", "RA2", "2024-01-02T12:00:00.0000000+01:00"),
        ),
        (
            header("Injection", 3, 1),
            injection("Sample A", "RA1", "2024-01-02T11:00:00.0000000+01:00"),
        ),
        (
            header("Signal", 4, 3),
            signal("Pump_Pressure", &id(1), "bar", "Pressure", 4),
        ),
        (
            header("Signal", 5, 3),
            signal("UV_VIS_1", &id(2), "mAU", "Absorbance", 3),
        ),
        (
            header("Signal", 6, 2),
            signal("UV_VIS_1", &id(3), "mAU", "Absorbance", 2),
        ),
        (
            header("MSRawItem", 7, 2),
            signal("MSDevice", &id(4), "", "", 0),
        ),
        (
            header("AuditTrail", 8, 2),
            signal("Audit", &id(5), "", "", 0),
        ),
        (
            header("Signal", 9, 3),
            signal_at("WVL:254 nm", "UV_VIS_2", &id(6), ["mAU", "Absorbance"], 5),
        ),
        (header("SpectralField", 10, 3), array("3DFIELD", &id(7))),
    ];
    let heads = items.iter().map(|i| field(18, &i.0));
    // a body with the id of its item
    let body = |id: u8, b: &[u8]| field(19, &[b, &field(25, &[id; 18])].concat());
    let bodies = (1u8..).zip(&items).map(|(id, i)| body(id, &i.1));
    let old = signal("Older name", &id(3), "mAU", "Absorbance", 2);
    heads
        .chain(bodies)
        .chain([body(5, &old)])
        .flatten()
        .collect()
}

/// A sequence of two injections, the later one first: each with a UV channel. The first in time has another
/// one, a pump pressure and the spectra of a diode array, the other a mass spectrometer. The list keeps an older version of a channel.
pub fn cmbx() -> Vec<u8> {
    let head = section(b"SignHdr\0", b"invented");
    let pump = [
        head.clone(),
        steps(0.0, &[10_000, 10_050, 9_950]),
        steps(0.025, &[9_950]),
    ];
    let uv = [
        head.clone(),
        packed(&[(0.0, 0.5)]),
        packed(&[(0.5, 1.5), (1.0, -0.25)]),
    ];
    let second = [head, packed(&[(0.0, 3.0), (0.5, 4.0)])];
    let raw = |k: u32| format!("{k}_10111200{k}.raw");
    let list: String = (1..=7)
        .map(|k| {
            let (file, id) = (raw(k), raw_id(k));
            format!("<ChromeleonElement RawDataFilename=\"{file}\" RawDataFileId=\"{id}\" />")
        })
        .collect();
    let files = [
        ("seq.cmd".to_string(), sequence()),
        (raw(1), pump.concat()),
        (raw(2), uv.concat()),
        (raw(3), second.concat()),
        (raw(4), b"unknown".to_vec()),
        (raw(6), changes(&[0, 150, 400, 350, -200])),
        (
            raw(7),
            spectra(&[
                spectrum(0.5, 200.0, &[100, 150, -50]),
                spectrum(1.0, 200.0, &[200, 0, 400]),
            ]),
        ),
        (
            "header.xml".to_string(),
            format!("<ChromeleonHeader>{list}</ChromeleonHeader>").into(),
        ),
    ];
    zip(&files.each_ref().map(|f| (f.0.as_str(), f.1.clone())))
}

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
