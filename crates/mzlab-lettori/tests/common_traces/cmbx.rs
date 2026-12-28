//! A Chromeleon backup (`.cmbx`) of invented numbers, with or without the `.raw` of a mass spectrometer.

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

fn deflate(b: &[u8]) -> Vec<u8> {
    let mut e = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::fast());
    std::io::Write::write_all(&mut e, b).unwrap();
    e.finish().unwrap()
}

/// A zip of stored files.
pub fn zip(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
    zip_of(files, "")
}

/// A zip of stored files, except the one called `packed`.
fn zip_of(files: &[(&str, Vec<u8>)], packed: &str) -> Vec<u8> {
    let (mut out, mut list) = (Vec::new(), Vec::new());
    for (name, b) in files {
        let at = out.len() as u32;
        let method = if *name == packed { 8 } else { 0 };
        let mut h = vec![20, 0, 0, 0, method, 0, 0, 0, 0, 0];
        h.extend(crc32(b).to_le_bytes());
        let whole = b.len() as u32;
        let b = &if method == 0 { b.clone() } else { deflate(b) };
        h.extend((b.len() as u32).to_le_bytes());
        h.extend(whole.to_le_bytes());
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

/// The `.cmd` of [`cmbx`], with a mass spectrometer in the injection `with_masses`.
fn sequence(with_masses: u8) -> Vec<u8> {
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
            header("MSRawItem", 7, with_masses),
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
    backup(2, b"unknown")
}

/// The same with the Thermo `.raw` of the mass spectrometer, packed, in the first injection in time.
pub fn cmbx_with(run: &[u8]) -> Vec<u8> {
    backup(3, run)
}

/// A Thermo `.raw` with survey scans and their MS2.
pub fn thermo() -> Vec<u8> {
    mzlab_rawsynth::set::files().swap_remove(0).bytes
}

fn backup(with_masses: u8, run: &[u8]) -> Vec<u8> {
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
        ("seq.cmd".to_string(), sequence(with_masses)),
        (raw(1), pump.concat()),
        (raw(2), uv.concat()),
        (raw(3), second.concat()),
        (raw(4), run.to_vec()),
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
    let packed = if run == b"unknown" {
        String::new()
    } else {
        raw(4)
    };
    let files = files.each_ref().map(|f| (f.0.as_str(), f.1.clone()));
    zip_of(&files, &packed)
}
