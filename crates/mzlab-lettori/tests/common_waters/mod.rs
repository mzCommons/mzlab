//! A MassLynx folder built in memory for the tests of the module `waters`: function 1 scans (8-byte records), function 2 is an MRM function with two channels (4-byte values).
//! The encoders here are the inverse of the ones in `src/waters/dat.rs` and `mrm.rs`; `tools/waters_sintetico.py` writes the same folder for the browser test.
#![allow(dead_code)]

use mzlab_core::readers::{FileSet, Member};

/// The m/z word of the 8- and 12-byte records: 5-bit exponent on top, 27-bit mantissa with the leading one at bit 26.
pub fn word_mz(mz: f64) -> u32 {
    let e = mz.log2().floor() as i32 + 1;
    let m = (mz / 2f64.powi(e) * f64::from(1u32 << 27)).round() as u32;
    ((e as u32) << 27) | (m & 0x07FF_FFFF)
}

/// The intensity word: 21-bit mantissa with the leading one at bit 20, 5-bit exponent at bit 22.
pub fn word_int(i: u32) -> u32 {
    let e = (31 - i.leading_zeros()) as i32 + 1;
    let m = ((f64::from(i) * 2f64.powi(21 - e)).round() as u32) & 0x001F_FFFF;
    ((e as u32) << 22) | m
}

/// One row of `_FUNCnnn.IDX`, variant A (22 bytes).
pub fn idx_row(offset: u32, count: u32, tic: f32, rt_min: f32) -> Vec<u8> {
    let mut r = vec![0u8; 22];
    r[0..4].copy_from_slice(&offset.to_le_bytes());
    r[4..8].copy_from_slice(&(count | 0x1800_0000).to_le_bytes());
    r[8..12].copy_from_slice(&tic.to_le_bytes());
    r[12..16].copy_from_slice(&rt_min.to_le_bytes());
    r
}

/// A 416-byte record of `_FUNCTNS.INF`: type, subtype, cycle time and the 32 slots (Q1 or low mass at +0xA0, Q3 or high mass at +0x120, dwell at +0x20).
pub fn function_record(kind: u8, below: u8, cycle_s: f32, channels: &[(f32, f32, f32)]) -> Vec<u8> {
    let mut r = vec![0u8; 416];
    r[0] = kind;
    r[1] = below;
    r[2..6].copy_from_slice(&cycle_s.to_le_bytes());
    for (k, (q1, q3, dw)) in channels.iter().enumerate() {
        r[0x20 + 4 * k..0x24 + 4 * k].copy_from_slice(&dw.to_le_bytes());
        r[0xA0 + 4 * k..0xA4 + 4 * k].copy_from_slice(&q1.to_le_bytes());
        r[0x120 + 4 * k..0x124 + 4 * k].copy_from_slice(&q3.to_le_bytes());
    }
    r
}

/// The peaks of scan `k` of function 1: (m/z, intensity).
pub fn peaks(k: u32) -> Vec<(f64, u32)> {
    vec![
        (150.0 + f64::from(k), 1000 + 10 * k),
        (300.25, 5000),
        (450.5, 250 * (k + 1)),
    ]
}

/// The MRM values of scan `k` of function 2 (two channels).
pub fn mrm_channels(k: u32) -> [u32; 2] {
    [100 * (k + 1), 7 * k + 3]
}

pub const RT: [f32; 3] = [0.5, 1.0, 1.5];

fn member(folder: &str, name: &str, byte: Vec<u8>) -> Member {
    Member {
        name: format!("{folder}/{name}"),
        dim: byte.len() as u64,
        data: Box::new(byte),
        sha1: None,
    }
}

/// The files of the folder as `(name, bytes)`.
pub fn folder_file() -> Vec<(String, Vec<u8>)> {
    let mut funtns = function_record(0x12, 0x25, 1.0, &[(100.0, 1000.0, 0.0)]);
    funtns.extend(function_record(
        0x29,
        0x01,
        1.0,
        &[(200.1, 100.2, 0.05), (300.3, 150.4, 0.05)],
    ));
    let (mut dat1, mut idx1, mut dat2, mut idx2) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (k, rt) in RT.iter().enumerate() {
        let k = k as u32;
        let off = dat1.len() as u32;
        let mut tic = 0f32;
        for (mz, i) in peaks(k) {
            dat1.extend(word_int(i).to_le_bytes());
            dat1.extend(word_mz(mz).to_le_bytes());
            tic += i as f32;
        }
        idx1.extend(idx_row(off, 3, tic, *rt));
        let off = dat2.len() as u32;
        let v = mrm_channels(k);
        for x in v {
            dat2.extend(((21u32 << 22) | x).to_le_bytes());
        }
        idx2.extend(idx_row(off, 2, (v[0] + v[1]) as f32, *rt));
    }
    let header = "$$ Version: 01.00\r\n$$ Acquired Name: SYN_001\r\n$$ Acquired Date: 30-Apr-2022\r\n$$ Acquired Time: 00:26:58\r\n\
$$ Instrument: XEVO-TQXS#SYN0001\r\n$$ Sample Description: synthetic sample\r\n$$ Bottle Number: 1:34\r\n$$ User Name: Mario Rossi\r\n\
$$ Cal Function 1: 0,1,T1\r\n"
        .as_bytes()
        .to_vec();
    vec![
        ("_FUNCTNS.INF".into(), funtns),
        ("_FUNC001.DAT".into(), dat1),
        ("_FUNC001.IDX".into(), idx1),
        ("_FUNC002.DAT".into(), dat2),
        ("_FUNC002.IDX".into(), idx2),
        ("_HEADER.TXT".into(), header),
    ]
}

/// The folder `SYN_001.raw` as a `FileSet`.
pub fn synthetic_set() -> FileSet {
    FileSet {
        members: folder_file()
            .into_iter()
            .map(|(n, b)| member("SYN_001.raw", &n, b))
            .collect(),
    }
}

/// A `FileSet` from `(name, bytes)` files.
pub fn file_set(file: Vec<(String, Vec<u8>)>) -> FileSet {
    FileSet {
        members: file
            .into_iter()
            .map(|(n, b)| member("X.raw", &n, b))
            .collect(),
    }
}

/// Every key of the `method/1` document and of its sections is one the schema knows; returns the parsed document.
pub fn check_schema(method: &str, label: &str) -> serde_json::Value {
    let doc: serde_json::Value =
        serde_json::from_str(method).unwrap_or_else(|e| panic!("{label}: {e}"));
    let schema: serde_json::Value =
        serde_json::from_str(include_str!("../../../../mzlab/web/schemi/method-1.json")).unwrap();
    for (key, value) in doc.as_object().unwrap() {
        let section = &schema["properties"][key.as_str()];
        assert!(!section.is_null(), "{label}: {key} is not in the schema");
        if let (Some(known_ones), Some(ha)) = (section["properties"].as_object(), value.as_object())
        {
            for k in ha.keys() {
                assert!(
                    known_ones.contains_key(k),
                    "{label}: {key}.{k} is not in the schema"
                );
            }
        }
    }
    doc
}

/// The polynomial of both functions of `flags_folder` (`_HEADER.TXT` `Cal Function N: C0,C1,T1`).
pub const FLAGS_CAL: (f64, f64) = (0.0005, 1.0001);

/// One row of variant A with the whole word at byte 4 given: count in the low 22 bits, flags above.
pub fn idx_row_word(offset: u32, word: u32, tic: f32, rt_min: f32) -> Vec<u8> {
    let mut r = idx_row(offset, 0, tic, rt_min);
    r[4..8].copy_from_slice(&word.to_le_bytes());
    r
}

/// A folder whose index marks are set both ways: function 1 continuum scans stored uncalibrated (mark 0x18, 8-byte records; odd scans also set bit 22
/// above the 22-bit count), function 2 centroid scans the acquisition stored calibrated (mark 0x4C, 12-byte records). Both have a `Cal Function` line;
/// `mark2` replaces the mark of function 2 (an unknown one for the notice test). The peaks of scan `k` are `peaks(k)` in both.
pub fn flags_folder(mark2: u8) -> Vec<(String, Vec<u8>)> {
    let mut inf = function_record(0x12, 0x25, 1.0, &[(100.0, 1000.0, 0.0)]);
    inf.extend(function_record(0x0D, 0x25, 1.0, &[(100.0, 1000.0, 0.0)]));
    let (mut dat1, mut idx1, mut dat2, mut idx2) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (k, rt) in RT.iter().enumerate() {
        let p = peaks(k as u32);
        let tic = p.iter().map(|x| x.1 as f32).sum();
        let flag = if k % 2 == 1 { 1 << 22 } else { 0 };
        idx1.extend(idx_row_word(
            dat1.len() as u32,
            0x1800_0000 | flag | 3,
            tic,
            *rt,
        ));
        idx2.extend(idx_row_word(
            dat2.len() as u32,
            (u32::from(mark2) << 24) | 3,
            tic,
            *rt,
        ));
        for (mz, i) in p {
            dat1.extend(word_int(i).to_le_bytes());
            dat1.extend(word_mz(mz).to_le_bytes());
            dat2.extend(word_int(i).to_le_bytes());
            dat2.extend(word_mz(mz).to_le_bytes());
            dat2.extend([0u8; 4]);
        }
    }
    let (a, b) = FLAGS_CAL;
    let header = format!("$$ Acquired Name: FLAGS_001\r\n$$ Cal Function 1: {a},{b},T1\r\n$$ Cal Function 2: {a},{b},T1\r\n");
    vec![
        ("_FUNCTNS.INF".into(), inf),
        ("_FUNC001.DAT".into(), dat1),
        ("_FUNC001.IDX".into(), idx1),
        ("_FUNC002.DAT".into(), dat2),
        ("_FUNC002.IDX".into(), idx2),
        ("_HEADER.TXT".into(), header.into_bytes()),
    ]
}

/// Drift bins of `drift_folder` and pushes per second: a bin lasts 0.0625 ms.
pub const BINS: u32 = 60;
pub const PUSHER_HZ: i16 = 16_000;

/// The points of frame `k` of `drift_folder` as (place in `peaks(k)`, bin, counts): the counts of a peak over three bins, the last one of a peak in the first
/// bin of the next.
pub fn drift_points(k: u32) -> Vec<(usize, u32, u32)> {
    let mut v = Vec::new();
    for (j, (_, y)) in peaks(k).iter().enumerate() {
        let b = 10 + 2 * j as u32;
        v.extend([
            (j, b, y / 4),
            (j, b + 1, y / 2),
            (j, b + 2, y - y / 4 - y / 2),
        ]);
    }
    v
}

/// An `.STS` table of one column of 16 bits, the pusher frequency, named or with a blank name (a Cyclic IMS).
pub fn sts_pusher(rows: usize, hertz: i16, named: bool) -> Vec<u8> {
    let mut b = vec![0u8; 80];
    b[0..2].copy_from_slice(&80u16.to_le_bytes());
    b[4..6].copy_from_slice(&2u16.to_le_bytes());
    b[6..8].copy_from_slice(&1u16.to_le_bytes());
    b[32] = 0x4C;
    b[34] = 1;
    if named {
        b[38..54].copy_from_slice(b"Pusher Frequency");
    }
    (0..rows).for_each(|_| b.extend(hertz.to_le_bytes()));
    b
}

/// An LZRW3 block of literals only.
fn literals(v: &[u8]) -> Vec<u8> {
    let mut b = vec![0u8; 4];
    for c in v.chunks(16) {
        b.extend([0, 0]);
        b.extend(c);
    }
    b
}

/// The differences of `v` in 16 bits (`signed` or not) and, for the ones that do not fit, their pairs (place, difference).
fn differences(v: &[u32], signed: bool) -> (Vec<u8>, Vec<u8>) {
    let (mut near, mut far, mut last) = (Vec::new(), Vec::new(), 0i64);
    for (i, x) in v.iter().enumerate() {
        let d = i64::from(*x) - last;
        last = i64::from(*x);
        let fits = if signed {
            i16::try_from(d).is_ok()
        } else {
            u16::try_from(d).is_ok()
        };
        if !fits {
            far.extend((i as u32).to_le_bytes());
            far.extend((d as i32).to_le_bytes());
        }
        near.extend((if fits { d as i16 as u16 } else { 0 }).to_le_bytes());
    }
    (near, far)
}

/// A frame of `drift_files`: retention time in s, points as (channel, bin, counts).
type DriftFrame = (f32, Vec<(u32, u32, u32)>);

/// `_func001.ind` and `_func001.cdt` of `frames`, plain (version 0) or packed (version 2).
pub fn drift_files(frames: &[DriftFrame], packed: bool) -> (Vec<u8>, Vec<u8>) {
    let le = |v: &[u32]| -> Vec<u8> { v.iter().flat_map(|x| x.to_le_bytes()).collect() };
    let mut ind = if packed {
        vec![2, 1, 2, 0x22]
    } else {
        vec![0, 1, 1, 0]
    };
    ind.extend(BINS.to_le_bytes());
    ind.extend([0u8; 28]);
    let mut cdt = Vec::new();
    for (rt, p) in frames {
        let bin = |b: u32| p.iter().filter(move |x| x.1 == b).collect::<Vec<_>>();
        let (mut n, mut far) = (Vec::new(), [Vec::new(), Vec::new()]);
        let (mut a, mut c, mut far_a, mut far_c) = (vec![], vec![], vec![], vec![]);
        for b in 0..BINS {
            let mut x = bin(b);
            x.sort();
            let column = [
                x.iter().map(|p| p.0).collect::<Vec<u32>>(),
                x.iter().map(|p| p.2).collect(),
            ];
            n.push(x.len() as u32);
            if !packed {
                a.extend(le(&column[0]));
                c.extend(le(&column[1]));
                continue;
            }
            let (near, wide) = differences(&column[0], false);
            far[0].push(wide.len() as u32);
            a.extend(near);
            far_a.extend(wide);
            let (near, wide) = differences(&column[1], true);
            far[1].push(wide.len() as u32);
            c.extend(near);
            far_c.extend(wide);
        }
        let mut flags = vec![0u8; p.len()];
        if packed {
            (a, c, flags) = (literals(&a), literals(&c), literals(&flags));
        }
        ind.extend(le(&[a.len() as u32, c.len() as u32, flags.len() as u32]));
        ind.extend(le(&[&far[0][..], &far[1]].concat()));
        ind.extend(rt.to_le_bytes().repeat(BINS as usize));
        ind.extend(le(&n));
        ind.extend(vec![0u8; 4 * BINS as usize]);
        cdt.extend([a, far_a, c, far_c, flags].concat());
    }
    (ind, cdt)
}

/// The channel of peak `j`: far enough from the one before that the difference takes more than 16 bits.
pub fn channel(j: usize) -> u32 {
    40_000 + 70_000 * j as u32
}

/// `folder_file` whose function 1 is an ion-mobility one: `drift_points` in its frames, with a point of no counts in each. `twins`: every frame is followed by
/// one of zeros at the same time.
pub fn drift_folder(packed: bool, twins: bool) -> Vec<(String, Vec<u8>)> {
    let mut frames = Vec::new();
    for (k, rt) in RT.iter().enumerate() {
        let p = drift_points(k as u32).into_iter();
        let mut p: Vec<_> = p.map(|(j, b, y)| (channel(j), b, y)).collect();
        p.push((channel(1) + 5, 3, 0));
        frames.push((rt * 60.0, p));
        if twins {
            frames.push((rt * 60.0, vec![(channel(0), 3, 0)]));
        }
    }
    let (ind, cdt) = drift_files(&frames, packed);
    let mut f = folder_file();
    f.push(("_func001.ind".into(), ind));
    f.push(("_func001.cdt".into(), cdt));
    f.push(("_FUNC001.STS".into(), sts_pusher(3, PUSHER_HZ, !packed)));
    let title = "Function Parameters - Function 1 - TOF PARENT FUNCTION\r\n[MOBILITY]\r\nMaintain Mobility Separation\t\t\tYES\r\n";
    f.push(("_extern.inf".into(), title.as_bytes().to_vec()));
    f
}
