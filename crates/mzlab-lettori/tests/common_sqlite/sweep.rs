//! A synthetic diaPASEF folder (invented numbers, no lab data) whose isolation window can move at every mobility scan.

use super::{db_rows, pasef, tdf_rows, V};

pub const CYCLES: usize = 4;
pub const SCANS: u32 = 60;

/// `CYCLES` times an MS1 frame and a diaPASEF frame; `height`: scans of one window, `step`: how far its centre moves to the next (the width is 24).
/// Gives `analysis.tdf` and `analysis.tdf_bin`.
pub fn folder(height: u32, step: f64) -> (Vec<u8>, Vec<u8>) {
    let (mut bin, mut at, mut peaks) = (Vec::new(), Vec::new(), Vec::new());
    for f in 0..CYCLES as u32 * 2 {
        let scan = |s: u32| -> Vec<(u32, u32)> {
            (0..1 + (s + f) % 3)
                .map(|p| (30_000 + p * 5_000 + s % 7, 10 + s + f))
                .collect()
        };
        let points: Vec<Vec<(u32, u32)>> = (0..SCANS).map(scan).collect();
        at.push(bin.len() as i64);
        peaks.push(points.iter().map(Vec::len).sum::<usize>() as i64);
        bin.extend(pasef::block(&points));
    }
    let mut tables = tdf_rows(&at, 0, &vec![1; at.len()]);
    for (k, row) in tables[0].2.iter_mut().enumerate() {
        row[4] = V::I(if k % 2 == 0 { 0 } else { 9 });
        row[8] = V::I(i64::from(SCANS));
        row[9] = V::I(peaks[k]);
    }
    let windows = (0..SCANS / height).map(|w| {
        vec![
            V::I(1),
            V::I(i64::from(w * height)),
            V::I(i64::from((w + 1) * height)),
            V::R(900.0 - step * f64::from(w)),
            V::R(24.0),
            V::R(20.0),
        ]
    });
    let frames = (1..=CYCLES as i64).map(|c| vec![V::I(2 * c), V::I(1)]);
    tables.push(("DiaFrameMsMsWindows", "CREATE TABLE DiaFrameMsMsWindows (WindowGroup INTEGER, ScanNumBegin INTEGER, ScanNumEnd INTEGER, IsolationMz REAL, IsolationWidth REAL, CollisionEnergy REAL)", windows.collect()));
    tables.push((
        "DiaFrameMsMsInfo",
        "CREATE TABLE DiaFrameMsMsInfo (Frame INTEGER, WindowGroup INTEGER)",
        frames.collect(),
    ));
    let meta = vec![vec![V::T("TimsCompressionType"), V::T("2")]];
    tables.push((
        "GlobalMetadata",
        "CREATE TABLE GlobalMetadata (Key TEXT, Value TEXT)",
        meta,
    ));
    (db_rows(&tables), bin)
}
