//! Invented detector files, built as the layouts in `docs/agenti/agilent-detectors.md` say.

use std::sync::Arc;

use super::*;

fn wide(b: &mut [u8], at: usize, s: &str) {
    b[at] = s.len() as u8;
    for (k, c) in s.bytes().enumerate() {
        b[at + 1 + 2 * k] = c;
    }
}

fn put(b: &mut [u8], at: usize, v: &[u8]) {
    b[at..at + v.len()].copy_from_slice(v);
}

/// Three wavelengths (200, 202, 204 nm) at a factor of 0.5.
fn uv(rows: &[(u32, [i32; 3])], declared: u32) -> Vec<u8> {
    let mut b = vec![0u8; UV_DATA];
    put(&mut b, 0, b"\x03131");
    put(&mut b, 0x116, &declared.to_be_bytes());
    put(&mut b, 0xC0D, &0.5f64.to_be_bytes());
    wide(&mut b, 0xC15, "mAU");
    for (ms, y) in rows {
        let mut body = Vec::new();
        let mut last = 0i32;
        for v in y {
            match i16::try_from(v - last).ok().filter(|d| *d != i16::MIN) {
                Some(d) => body.extend(d.to_le_bytes()),
                None => {
                    body.extend(i16::MIN.to_le_bytes());
                    body.extend(v.to_le_bytes());
                }
            }
            last = *v;
        }
        b.extend(UV_KIND.to_le_bytes());
        b.extend(((UV_HEAD + body.len()) as u16).to_le_bytes());
        b.extend(ms.to_le_bytes());
        for w in [4000u16, 4080, 40] {
            b.extend(w.to_le_bytes());
        }
        b.extend([0u8; 8]);
        b.extend(body);
    }
    b
}

fn head(version: &str, unit: &str, says: &str, ends: [[u8; 4]; 2]) -> Vec<u8> {
    let mut b = vec![0u8; CH_DATA];
    b[0] = version.len() as u8;
    put(&mut b, 1, version.as_bytes());
    put(&mut b, 0x11A, &ends[0]);
    put(&mut b, 0x11E, &ends[1]);
    wide(&mut b, 0x104C, unit);
    wide(&mut b, 0x1075, says);
    put(&mut b, 0x1274, &1.0f64.to_be_bytes());
    put(&mut b, 0x127C, &0.25f64.to_be_bytes());
    b
}

const ROWS: [(u32, [i32; 3]); 3] = [
    (60_000, [10, 20, -30]),
    (120_000, [4, 100_004, 100_000]),
    (180_000, [-2, 0, 2]),
];

#[test]
fn the_uv_spectra_are_read_with_their_wavelengths() {
    // what follows the last record is the table of the times
    let mut b = uv(&ROWS, 3);
    b.extend([0x44, 0, 0xa0, 5, 1, 0, 0, 0, 0x10, 0, 0, 0]);
    let u = Uv::read(Arc::new(b)).unwrap();
    assert_eq!(u.lost, 0);
    let t = u.trace();
    assert_eq!((t.id.as_str(), t.kind), ("DAD TWC", ChromKind::Pda));
    assert_eq!(t.time, [1.0, 2.0, 3.0]);
    assert_eq!(t.intensity, [0.0, 100_004.0, 0.0]);
    let m = u.matrix();
    assert_eq!(m.wavelengths_nm, [200.0, 202.0, 204.0]);
    assert_eq!((m.wl_step_nm, m.duration_min), (2.0, 2.0));
    assert_eq!(
        m.matrix_mau,
        [5.0, 10.0, -15.0, 2.0, 50_002.0, 50_000.0, -1.0, 0.0, 1.0]
    );
    assert_eq!(m.twc_mau, t.intensity);
}

#[test]
fn a_damaged_or_cut_uv_file_keeps_the_spectra_that_read() {
    let whole = uv(&ROWS, 3);
    let cut = Uv::read(Arc::new(whole[..whole.len() - 4].to_vec())).unwrap();
    assert_eq!((cut.time.len(), cut.lost), (2, 1));
    // the second record on other wavelengths: left out, the third stays
    let mut other = whole.clone();
    let second = UV_DATA + UV_HEAD + 6;
    put(&mut other, second + 8, &5000u16.to_le_bytes());
    let u = Uv::read(Arc::new(other)).unwrap();
    assert_eq!((u.trace().time, u.lost), (vec![1.0, 3.0], 1));
    assert_eq!(u.matrix().matrix_mau.len(), 6);
    // a record longer than its values
    let mut long = whole.clone();
    put(&mut long, UV_DATA + 12, &80u16.to_le_bytes());
    assert!(Uv::read(Arc::new(long)).is_none());
    for n in 0..whole.len() {
        let _ = Uv::read(Arc::new(whole[..n].to_vec()));
    }
    assert!(Uv::read(Arc::new(b"\x0231".to_vec())).is_none());
}

#[test]
fn a_trace_of_version_130() {
    let ends = [(-1000i32).to_be_bytes(), 2000i32.to_be_bytes()];
    let mut b = head("130", "mAU", "DAD A, Sig=254,4 Ref=off", ends);
    // two blocks: 8, 6 and then a value in full, one less than that
    b.extend([0x10, 2, 0, 8, 0xff, 0xfe]);
    b.extend([0x10, 2, 0x80, 0, 0, 1, 0, 0, 0xff, 0xff, 0, 0]);
    let (t, lost) = signal("dad1A.ch", &b).unwrap();
    assert_eq!(t.id, "DAD1A: Sig=254,4 Ref=off");
    assert_eq!(
        (t.kind, t.unit.as_str(), lost),
        (ChromKind::Pda, "mAU", None)
    );
    assert_eq!(t.intensity, [3.0, 2.5, 16385.0, 16384.75]);
    let ms: Vec<f64> = t.time.iter().map(|m| (m * 60000.0).round()).collect();
    assert_eq!(ms, [-1000.0, 0.0, 1000.0, 2000.0]);
    // a cut one has no length to place its points on: it is refused, at any byte
    for n in 0..b.len() {
        assert!(signal("dad1A.ch", &b[..n]).is_err(), "{n}");
    }
}

#[test]
fn a_trace_of_version_181() {
    let ends = [10.0f32.to_be_bytes(), 210.0f32.to_be_bytes()];
    let mut b = head("181", "pA", "", ends);
    // the value 4 in full, then slopes 2, 2 and 1
    b.extend([0x7f, 0xff, 0, 0, 0, 0, 0, 4, 0, 2, 0, 0, 0xff, 0xff]);
    let (t, _) = signal("FID1A.CH", &b).unwrap();
    assert_eq!((t.id.as_str(), t.kind), ("FID1A", ChromKind::Analog));
    assert_eq!(t.intensity, [2.0, 2.5, 3.0, 3.25]);
    let ms: Vec<f64> = t.time.iter().map(|m| (m * 60000.0).round()).collect();
    assert_eq!(ms, [10.0, 60.0, 110.0, 160.0]);
    // without its last value the step is no whole millisecond
    assert!(signal("FID1A.CH", &b[..b.len() - 2]).is_err());
    // a negative value in full
    b.extend([0x7f, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xfc]);
    put(&mut b, 0x11E, &260.0f32.to_be_bytes());
    assert_eq!(signal("FID1A.CH", &b).unwrap().0.intensity[4], 0.0);
}

#[test]
fn a_trace_of_version_179_keeps_what_a_cut_leaves() {
    let ends = [0.0f32.to_be_bytes(), 60_000.0f32.to_be_bytes()];
    let mut b = head("179", "pA", "Front Signal", ends);
    put(&mut b, 0x116, &3u32.to_be_bytes());
    for v in [4.0f64, 8.0, 12.0] {
        b.extend(v.to_le_bytes());
    }
    let (t, lost) = signal("FID1A.ch", &b).unwrap();
    assert_eq!((t.id.as_str(), lost), ("FID1A: Front Signal", None));
    assert_eq!(
        (t.time, t.intensity),
        (vec![0.0, 0.5, 1.0], vec![2.0, 3.0, 4.0])
    );
    let (t, lost) = signal("FID1A.ch", &b[..b.len() - 1]).unwrap();
    assert_eq!(t.time, [0.0, 0.5]);
    assert_eq!(lost.as_deref(), Some("2 of 3 points read"));
}

#[test]
fn the_files_not_read_are_named() {
    let old = b"\x0230".to_vec();
    let files: Vec<(String, Arc<Vec<u8>>)> = [
        ("ADC1A.ch", old),
        ("dad1.uv", uv(&ROWS, 5)),
        ("dad2.uv", uv(&ROWS, 3)),
    ]
    .into_iter()
    .map(|(n, b)| (n.to_string(), Arc::new(b)))
    .collect();
    let f = read(&files);
    assert_eq!(f.files, ["dad1.uv"]);
    assert_eq!(f.traces.len(), 1);
    assert_eq!(
        f.notes,
        [
            "ADC1A.ch: version 30 of the file is not known",
            "dad1.uv: 3 of 5 UV spectra read",
            "dad2.uv: its spectra are not read"
        ]
    );
    assert_eq!(f.damaged, 2);
}
