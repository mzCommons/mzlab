//! A synthetic LCMS-2020 `.lcd` with centroid and profile scans of the same ions (invented numbers, docs/agenti/shimadzu.md).
#![allow(dead_code)]

use super::ole::ole;

fn u32s(v: &[u32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

/// Samples of a profile record of `lcd2020_profiles`: 1201 from m/z 100 to 220 (step 0.1), 12 before and 14 after.
const PROFILE_SAMPLES: usize = 12 + 1201 + 14;

/// An LCMS-2020 `.lcd` of `n` cycles, each a centroid scan and a profile scan of the same five ions over m/z 100-220. The profile peaks are `off` m/z away from the centroids;
/// the highest one is packed (`u16` from 0x8000 up).
pub fn lcd2020_profiles(n: usize, off: f64) -> Vec<u8> {
    let ions = [
        (110.0, 900u32),
        (125.0, 60_000),
        (150.5, 800),
        (180.0, 700),
        (205.0, 600),
    ];
    let head = |i: usize, profile: bool, npk: usize, samples: usize| {
        let mut r = vec![0u8; 64];
        r[0..4].copy_from_slice(&(i as u32).to_le_bytes());
        r[8] = u8::from(profile);
        r[44] = if profile { 0x51 } else { 0x41 };
        r[52] = if profile { 0 } else { 3 };
        r[54..56].copy_from_slice(&(npk as u16).to_le_bytes());
        r[60..64].copy_from_slice(&(samples as u32).to_le_bytes());
        r
    };
    let (mut raw, mut at, mut tic) = (Vec::new(), Vec::new(), Vec::<u64>::new());
    for i in 0..n {
        at.push(raw.len() as u32);
        // a low background makes the ions strong
        let mut pts: Vec<(u16, u32)> = (0..20).map(|k| (2010 + 110 * k, 9)).collect();
        pts.extend(ions.iter().map(|&(mz, y)| ((mz * 20.0) as u16, y)));
        pts.sort_unstable();
        raw.extend(head(2 * i, false, pts.len(), 0));
        for (mz, y) in &pts {
            raw.extend(mz.to_le_bytes());
            raw.extend(&y.to_le_bytes()[..3]);
        }
        tic.push(pts.iter().map(|p| u64::from(p.1)).sum());
        at.push(raw.len() as u32);
        raw.extend(head(2 * i + 1, true, 0, PROFILE_SAMPLES));
        let mut sum = 0;
        for j in 0..PROFILE_SAMPLES {
            let mz = 100.0 + (j as f64 - 12.0) / 10.0;
            let high: f64 = ions
                .iter()
                .map(|&(m, y)| f64::from(y) * (-((mz - m - off) / 0.3).powi(2)).exp())
                .sum();
            let y = high as u32;
            let (stored, y) = match y {
                0x8000.. => (0x8000 + (y / 32) as u16, y / 32 * 32),
                _ => (y as u16, y),
            };
            raw.extend(stored.to_le_bytes());
            sum += u64::from(y);
        }
        tic.push(sum * 2 / 3);
    }
    let mut status = vec![0u8; 64];
    status[12..18].copy_from_slice(&[2, 0, 100, 0, 220, 0]);
    let m = 2 * n as u32;
    ole(&[
        ("Mass Raw Data/MS Raw Data", raw),
        ("Mass Raw Data/Spectrum Index", u32s(&at)),
        (
            "Mass Raw Data/Retention Time",
            u32s(&(0..m).map(|i| 300 * i).collect::<Vec<_>>()),
        ),
        (
            "Mass Raw Data/TIC Data",
            tic.iter().flat_map(|x| x.to_le_bytes()).collect(),
        ),
        ("Mass Raw Data/Status", status),
    ])
}
