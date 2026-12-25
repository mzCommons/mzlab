#![cfg(feature = "waters")]
//! Continuum scans of 6-byte records, as a tandem quadrupole writes them: an ion count is a `u16` times a power of 4, and the counts of a scan add up to
//! the TIC of its index row. A scan that does not is left out and counted. Twin of `write_continuum` of `tools/waters_sintetico.py`.
mod common_waters;
use common_waters::*;
use mzlab_core::readers::{Limits, Losses, WATERS_DAMAGED};

type Points = Vec<(f64, f32)>;

/// Peaks of scan `k`: the third needs a power of 4 of 1, the fourth of 3.
fn continuum(k: u32) -> Vec<(f64, u32)> {
    vec![
        (150.5, 40 + k),
        (200.25, 32_000),
        (200.5, 80_000 + 4 * k),
        (300.75, 1_280_000),
    ]
}

/// A 6-byte record: the count over the power of 4 that brings it within 15 bits, then the m/z as a 4-bit exponent and a 24-bit mantissa.
fn record(mz: f64, count: u32) -> [u8; 6] {
    let (mut n, mut power) = (count, 0u8);
    while n > 0x7FFF {
        n >>= 2;
        power += 1;
    }
    let e = mz.log2().floor() as i32 + 1;
    let m = ((mz / 2f64.powi(e) * 2f64.powi(24)).round() as u32).to_le_bytes();
    let n = (n as u16).to_le_bytes();
    [n[0], n[1], (e as u8) << 4 | power, m[0], m[1], m[2]]
}

fn folder(scans: u32) -> Vec<(String, Vec<u8>)> {
    let (mut dat, mut idx) = (Vec::new(), Vec::new());
    for k in 0..scans {
        let p = continuum(k);
        let tic = p.iter().map(|x| x.1 as f32).sum();
        idx.extend(idx_row(dat.len() as u32, 4, tic, 0.1 * (k + 1) as f32));
        for (mz, i) in p {
            dat.extend(record(mz, i));
        }
    }
    let inf = function_record(0x06, 0x25, 1.0, &[(50.0, 850.0, 0.0)]);
    let header = "$$ Acquired Name: SCAN_001\r\n$$ Instrument: XEVO-TQS#SYN0003\r\n$$ Cal Function 1: 0.01,1.0007,T0\r\n";
    vec![
        ("_FUNCTNS.INF".into(), inf),
        ("_FUNC001.DAT".into(), dat),
        ("_FUNC001.IDX".into(), idx),
        ("_HEADER.TXT".into(), header.into()),
    ]
}

fn read(files: Vec<(String, Vec<u8>)>) -> (Vec<Points>, Losses) {
    let mut l = mzlab_lettori::open_bare(file_set(files), &Limits::default()).unwrap();
    let n = l.index(0).unwrap().len();
    let scans = (0..n)
        .map(|k| {
            let s = l.scan(0, k).unwrap();
            assert!(s.profile);
            s.mz.into_iter().zip(s.intensity).collect()
        })
        .collect();
    let lost = l.losses(0).unwrap();
    (scans, lost)
}

#[test]
fn counts_above_sixteen_bits_are_read() {
    let (scans, lost) = read(folder(5));
    assert_eq!((scans.len(), lost.lost()), (5, 0));
    for (k, s) in scans.iter().enumerate() {
        let want = continuum(k as u32);
        assert_eq!(s.len(), want.len());
        for (got, (mz, i)) in s.iter().zip(want) {
            // the `Cal Function` line of `folder`
            assert!((got.0 - (0.01 + 1.0007 * mz)).abs() < 1e-9, "{got:?}");
            assert_eq!(got.1, i as f32);
        }
    }
}

/// The counts of a single quadrupole at the top of a strong peak: the last peak of scan 2 is 4^6 times higher, a power of 9.
#[test]
fn the_strongest_scan_is_read() {
    let mut f = folder(5);
    let last = 2 * 24 + 18;
    assert_eq!(f[1].1[last + 2] & 0x0F, 3);
    f[1].1[last + 2] += 6;
    let strong = 1_280_000.0 * 4096.0;
    let tic: f32 = 42.0 + 32_000.0 + 80_008.0 + strong;
    f[2].1[2 * 22 + 8..2 * 22 + 12].copy_from_slice(&tic.to_le_bytes());
    let (scans, lost) = read(f);
    assert_eq!((scans.len(), lost.lost()), (5, 0));
    assert_eq!(scans[2][3].1, strong);
}

#[test]
fn a_scan_whose_counts_are_not_its_tic_is_left_out() {
    // the power of the third peak of scan 2 goes from 1 to 0, then to larger ones and to one no count needs
    for power in [0u8, 9, 13, 14] {
        let mut f = folder(5);
        f[1].1[2 * 24 + 14] = 8 << 4 | power;
        let (scans, lost) = read(f);
        assert_eq!((scans.len(), lost.lost()), (4, 1), "power {power}");
        assert_eq!(lost.cause, WATERS_DAMAGED);
        assert!(scans.iter().all(|s| s[0].1 != 42.0));
    }
}

#[test]
fn a_tic_that_is_something_else_leaves_out_nothing() {
    let mut f = folder(5);
    for row in f[2].1.chunks_exact_mut(22) {
        row[8..12].copy_from_slice(&7f32.to_le_bytes());
    }
    let (scans, lost) = read(f);
    assert_eq!((scans.len(), lost.lost()), (5, 0));
}
