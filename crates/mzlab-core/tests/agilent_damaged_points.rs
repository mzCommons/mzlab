//! Damaged bytes of `MSPeak.bin` or `MSProfile.bin` that still decode to numbers are not shown as a spectrum: the scan is refused when its points are not the
//! ones its record states (`TIC`, `MinX`, `MaxX`), and only where the records of the run are seen to state them. Synthetic folders, invented numbers.

#![allow(clippy::disallowed_methods)]

mod agilent_synth;

use agilent_synth::{datams::encode_data_ms, lc};
use mzlab_core::readers::{self, FileSet, Limits, Member, Reader};

const SCANS: usize = 12;
/// The scan whose bytes the tests damage (from 0).
const HIT: usize = 5;
const MZ: [f64; 4] = [110.5, 151.25, 223.0, 341.75];

fn member(n: &str, b: Vec<u8>) -> Member {
    Member {
        name: format!("x.d/AcqData/{n}"),
        dim: b.len() as u64,
        data: Box::new(b),
        sha1: None,
    }
}

/// The record `r` with its `TIC`, `MinX` and `MaxX`.
fn stated(mut r: Vec<u8>, tic: f64, ends: (f64, f64)) -> Vec<u8> {
    r[28..36].copy_from_slice(&tic.to_le_bytes());
    let at = r.len() - 40;
    r[at..at + 8].copy_from_slice(&ends.0.to_le_bytes());
    r[at + 8..at + 16].copy_from_slice(&ends.1.to_le_bytes());
    r
}

/// The intensities of scan `k`.
fn counts(k: usize) -> [f32; 4] {
    [40.0, 900.0, 30.0, 700.0].map(|v| v + k as f32)
}

/// A run of centroid scans (m/z as `f64`, intensities as `f32`), its records stating `tic` times the sum of the intensities.
fn centroids(tic: f64) -> (Vec<u8>, Vec<u8>) {
    let (mut data, mut records) = (Vec::new(), Vec::new());
    for k in 0..SCANS {
        let at = data.len() as i64;
        MZ.iter().for_each(|v| data.extend(v.to_le_bytes()));
        counts(k).iter().for_each(|v| data.extend(v.to_le_bytes()));
        let sum: f64 = counts(k).iter().map(|v| f64::from(*v)).sum();
        let r = lc::record(k as i32 + 1, 1, 3, at, 48, 4, 48);
        records.push(stated(r, sum * tic, (MZ[0], MZ[3])));
    }
    (lc::index(&records), data)
}

fn open(scan: Vec<u8>, name: &str, data: Vec<u8>) -> Box<dyn Reader> {
    let fs = FileSet {
        members: vec![
            member("MSScan.bin", scan),
            member("MSScan.xsd", lc::xsd("DataDependentScanParamType")),
            member(name, data),
        ],
    };
    readers::open(fs, &Limits::sito()).expect("the run opens")
}

/// The scans the reader refuses, each with an error of the file.
fn refused(l: &mut dyn Reader) -> Vec<usize> {
    let n = l.index(0).unwrap().len();
    assert_eq!(n, SCANS);
    (0..n)
        .filter(|&k| match l.scan(0, k) {
            Ok(_) => false,
            Err(e) => {
                assert_eq!(e.key, "err.file.agilent", "{e}");
                true
            }
        })
        .collect()
}

/// The scans refused after `damage` on the 48 bytes of scan `HIT`.
fn after(tic: f64, damage: impl Fn(&mut [u8])) -> Vec<usize> {
    let (scan, mut data) = centroids(tic);
    damage(&mut data[48 * HIT..48 * (HIT + 1)]);
    refused(&mut *open(scan, "MSPeak.bin", data))
}

fn put(block: &mut [u8], point: usize, mz: f64) {
    block[8 * point..8 * point + 8].copy_from_slice(&mz.to_le_bytes());
}

#[test]
fn an_intact_run_is_read_in_full() {
    let (scan, data) = centroids(1.0);
    let mut l = open(scan, "MSPeak.bin", data);
    assert!(refused(&mut *l).is_empty());
    let s = l.scan(0, HIT).unwrap();
    assert_eq!(s.mz, MZ);
    assert_eq!(s.intensity, counts(HIT));
}

#[test]
fn an_intensity_that_the_record_does_not_count_refuses_the_scan() {
    let gone = |b: &mut [u8]| b[32 + 4..32 + 8].copy_from_slice(&0f32.to_le_bytes());
    let huge = |b: &mut [u8]| b[32 + 4..32 + 8].copy_from_slice(&5e7f32.to_le_bytes());
    assert_eq!(after(1.0, gone), [HIT]);
    assert_eq!(after(1.0, huge), [HIT]);
}

#[test]
fn an_mz_out_of_the_stated_range_or_order_refuses_the_scan() {
    assert_eq!(after(1.0, |b| put(b, 3, 990.0)), [HIT]);
    assert_eq!(after(1.0, |b| put(b, 0, 20.0)), [HIT]);
    assert_eq!(after(1.0, |b| put(b, 1, 300.0)), [HIT]);
}

#[test]
fn a_position_of_zero_is_no_mz_whatever_the_records_state() {
    assert_eq!(after(1.0, |b| b[..32].fill(0)), [HIT]);
    assert_eq!(after(7.0, |b| b[..32].fill(0)), [HIT]);
}

#[test]
fn a_run_whose_records_state_another_total_is_not_held_to_it() {
    assert!(after(7.0, |_| ()).is_empty());
    let less = |b: &mut [u8]| b[32 + 4..32 + 8].copy_from_slice(&1f32.to_le_bytes());
    assert!(after(7.0, less).is_empty());
}

#[test]
fn a_qqq_profile_whose_axis_is_not_the_stated_one_is_refused() {
    // the first m/z and the step, then five intensities; the block of scan `HIT` starts at another m/z
    let (mut data, mut records) = (Vec::new(), Vec::new());
    for k in 0..SCANS {
        let at = data.len() as i64;
        let x0: f32 = if k == HIT { 260.0 } else { 200.0 };
        data.extend(x0.to_le_bytes());
        data.extend(0.5f32.to_le_bytes());
        for y in [0, 0, 60, 80, 0i32] {
            data.extend(y.to_le_bytes());
        }
        let r = lc::record(k as i32 + 1, 1, 2, at, 28, 5, 28);
        records.push(stated(r, 140.0, (200.0, 202.0)));
    }
    let mut l = open(lc::index(&records), "MSProfile.bin", data);
    assert_eq!(refused(&mut *l), [HIT]);
    // the axis is held to the record before its zeros are cut: the first point is not `MinX`
    assert_eq!(l.scan(0, 0).unwrap().mz, [200.5, 201.0, 201.5, 202.0]);
}

/// A run of QqQ profiles of 3000 points, three in four of them zero; the records state `tic(scan, sum)`. The scans refused after `damage` on the
/// intensities of scan `HIT`.
fn qqq_profiles(tic: impl Fn(usize, f64) -> f64, damage: impl Fn(&mut [i32])) -> Vec<usize> {
    let (mut data, mut records) = (Vec::new(), Vec::new());
    for k in 0..SCANS {
        let at = data.len() as i64;
        let mut y: Vec<i32> = (0..3000)
            .map(|i| if i % 4 == 0 { 7 + k as i32 } else { 0 })
            .collect();
        let sum = y.iter().map(|v| f64::from(*v)).sum::<f64>();
        if k == HIT {
            damage(&mut y);
        }
        data.extend(200f32.to_le_bytes());
        data.extend(0.125f32.to_le_bytes());
        y.iter().for_each(|v| data.extend(v.to_le_bytes()));
        let r = lc::record(k as i32 + 1, 1, 2, at, 12_008, 3000, 12_008);
        records.push(stated(r, tic(k, sum), (200.0, 200.0 + 2999.0 * 0.125)));
    }
    refused(&mut *open(lc::index(&records), "MSProfile.bin", data))
}

/// Sixteen bytes of junk are four points of a profile: a few counts in thousands of points, far less than a count for each of them.
#[test]
fn a_few_counts_lost_in_a_profile_of_thousands_of_points_refuse_the_scan() {
    assert!(qqq_profiles(|_, sum| sum, |_| ()).is_empty());
    for junk in [0, -1] {
        assert_eq!(
            qqq_profiles(|_, sum| sum, |y| y[1000..1004].fill(junk)),
            [HIT]
        );
        assert_eq!(
            qqq_profiles(|_, sum| sum, |y| y[1000..1128].fill(junk)),
            [HIT]
        );
    }
}

/// Profiles whose records state a rounded total are held to it with the slack of a count for each point, as before.
#[test]
fn a_profile_whose_records_round_the_total_keeps_its_slack() {
    assert!(qqq_profiles(|_, sum| sum * 1.001, |_| ()).is_empty());
    assert!(qqq_profiles(|_, sum| sum * 1.001, |y| y[1000..1004].fill(0)).is_empty());
    assert_eq!(
        qqq_profiles(|_, sum| sum * 1.001, |y| y[1000] = 90_000),
        [HIT]
    );
}

/// The first MassHunter programs state a total a few counts above the sum in some scans and the sum itself in the others: no scan is lost, whichever kind has the
/// majority among the scans read to learn.
#[test]
fn a_profile_whose_records_are_a_few_counts_off_in_some_scans_is_read_in_full() {
    for off in [2, 3] {
        let tic = |k: usize, sum: f64| {
            sum + if (k / 2).is_multiple_of(off) {
                9.0
            } else {
                0.0
            }
        };
        assert!(qqq_profiles(tic, |_| ()).is_empty(), "{off}");
        assert_eq!(qqq_profiles(tic, |y| y[1000] = 90_000), [HIT], "{off}");
    }
}

type Peaks = Vec<(u16, u16)>;

/// The scans refused in a `data.ms` of `SCANS` scans of `peaks` (m/z x 20, stored abundance) and `own` for `HIT`, whose records state `total(sum)`; then the
/// points of `HIT` become `damage`.
fn data_ms(
    peaks: &Peaks,
    own: &Peaks,
    damage: Option<&Peaks>,
    total: impl Fn(u32) -> u32,
) -> Vec<usize> {
    let scans: Vec<(u32, Peaks)> = (0..SCANS)
        .map(|k| {
            let p = if k == HIT { own } else { peaks };
            (60_000 + 300 * k as u32, p.clone())
        })
        .collect();
    let mut b = encode_data_ms(&scans);
    let size = 24 + 4 * (peaks.len() + 1);
    for k in 0..SCANS {
        let record = &mut b[0x140 + k * size..][..size];
        let (points, tail) = record.split_at_mut(size - 4);
        let sum = u32::from_be_bytes([tail[0], tail[1], tail[2], tail[3]]);
        tail.copy_from_slice(&total(sum).to_be_bytes());
        if let Some(hit) = damage.filter(|_| k == HIT) {
            // stored from the highest m/z down, after the base peak
            for (pair, p) in points[18..].chunks_exact_mut(4).zip(hit.iter().rev()) {
                pair[..2].copy_from_slice(&p.0.to_be_bytes());
                pair[2..].copy_from_slice(&p.1.to_be_bytes());
            }
        }
    }
    let member = Member {
        name: "x.D/data.ms".into(),
        dim: b.len() as u64,
        data: Box::new(b),
        sha1: None,
    };
    let fs = FileSet {
        members: vec![member],
    };
    refused(&mut *readers::open(fs, &Limits::sito()).expect("the run opens"))
}

/// Many points of about `level` counts.
fn many(level: u16) -> Peaks {
    (0..400u16)
        .map(|i| (1000 + 20 * i, level + i % 50))
        .collect()
}

/// Each abundance is cut to a whole number after the total was taken: half a count lost for each point is 1 % of a weak scan and nothing in a strong one.
#[test]
fn a_weak_scan_of_many_rounded_points_is_whole() {
    assert!(data_ms(&many(900), &many(20), None, |sum| sum + 200).is_empty());
}

#[test]
fn a_saturated_point_leaves_the_total_above_the_sum() {
    // the ceiling of a stored abundance: three octal steps and 14 bits
    let mut full = many(900);
    full[7].1 = 0xFFFF;
    assert!(data_ms(&full, &full, None, |sum| sum + 200).is_empty());
    let above = |sum| if sum > 8_000_000 { sum + 900_000 } else { sum };
    assert!(data_ms(&many(900), &full, None, above).is_empty());
    let below = |sum| if sum > 8_000_000 { sum - 900_000 } else { sum };
    assert_eq!(data_ms(&many(900), &full, None, below), [HIT]);
}

#[test]
fn a_damaged_abundance_of_a_data_ms_is_still_refused() {
    let (sound, mut one) = (many(900), many(900));
    one[7].1 = 0x8FFF;
    assert_eq!(data_ms(&sound, &sound, Some(&one), |sum| sum + 200), [HIT]);
    let gone: Peaks = sound.iter().map(|p| (p.0, 0)).collect();
    assert_eq!(data_ms(&sound, &sound, Some(&gone), |sum| sum + 200), [HIT]);
}

/// The run of `centroids` after `damage` on its records of 220 bytes: how many scans it lists, how many it counts as left out.
fn records_after(damage: impl Fn(&mut [u8])) -> (usize, usize) {
    let (mut scan, data) = centroids(1.0);
    damage(&mut scan[160..]);
    let mut l = open(scan, "MSPeak.bin", data);
    let listed = l.index(0).unwrap().len();
    (listed, l.losses(0).unwrap().lost())
}

#[test]
fn a_record_of_zeros_is_a_lost_scan_not_an_empty_one_at_time_zero() {
    assert_eq!(records_after(|_| ()), (SCANS, 0));
    let zeros = |b: &mut [u8]| b[220 * HIT..220 * (HIT + 1)].fill(0);
    assert_eq!(records_after(zeros), (SCANS - 1, 1));
}

#[test]
fn a_record_out_of_the_order_of_time_is_left_out_and_counted() {
    let time = |k: usize, t: f64| {
        move |b: &mut [u8]| b[220 * k + 12..220 * k + 20].copy_from_slice(&t.to_le_bytes())
    };
    // before, and after, every other scan
    assert_eq!(records_after(time(HIT, 0.001)), (SCANS - 1, 1));
    assert_eq!(records_after(time(HIT, 800.0)), (SCANS - 1, 1));
    // a file with its scans in another order keeps them all
    let turned = |b: &mut [u8]| (0..SCANS).for_each(|k| time(k, 9.0 - k as f64 * 0.5)(b));
    assert_eq!(records_after(turned), (SCANS, 0));
}
