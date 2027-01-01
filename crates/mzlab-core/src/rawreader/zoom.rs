//! The zoom scan of an ion trap: which MS2 scans of a `.raw` it was taken for, and the charge it measured for them.

use super::RawReader;
use crate::readers::ScanEntry;

pub(super) fn zoom(r: &ScanEntry) -> bool {
    r.filtro.contains(" Z ")
}

/// The row of the zoom scan of the MS2 in row `k`: the one right before it, or before the other MS2 of the same ion (an LCQ takes a centroid and then a
/// profile MS2 after one zoom).
fn zoom_row(index: &[ScanEntry], k: usize) -> Option<usize> {
    // level, precursors and energies of the filter: without the words of the acquisition, and without the scan range, which the charge can change
    let ion = |r: &ScanEntry| {
        let (_, t) = r.filtro.split_once(" ms")?;
        Some(t.split(" [").next().unwrap_or(t).to_string())
    };
    let own = ion(&index[k])?;
    let mut j = k.checked_sub(1)?;
    while !zoom(&index[j]) {
        if ion(&index[j]).as_ref() != Some(&own) {
            return None;
        }
        j = j.checked_sub(1)?;
    }
    Some(j)
}

/// The charge a zoom scan measured for the ion of the MS2 after it: an ion trap leaves 0 in the trailer of the MS2, and msconvert gives the zoom's.
pub(super) fn zoom_charge(l: &mut RawReader, k: usize, mz: Option<f64>) -> Option<i32> {
    let j = zoom_row(&l.indice, k)?;
    let idx = l.row(j).ok()?;
    let entry = l.raw.scan_index.get(idx as usize)?;
    if !(entry.low_mz..=entry.high_mz).contains(&mz?) {
        return None;
    }
    let scan = l.raw.run_header.sample_info.first_scan_number + idx;
    l.raw
        .scan_params(&mut l.src, scan)?
        .charge_state()
        .filter(|&z| z > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_zoom_scan_serves_every_ms2_of_its_ion() {
        let scan = |livello: u8, filter: &str| ScanEntry {
            id: String::new(),
            rt: 0.0,
            livello,
            polarita: 1,
            tic: 0.0,
            base_peak: None,
            filtro: filter.to_string(),
            precursore: None,
            position: None,
        };
        let rows = [
            scan(1, "+ p d Z ms [495.00-505.00]"),
            scan(2, "+ c d Full ms2 500.00@cid35.00 [150.00-1000.00]"),
            scan(2, "+ p d Full ms2 500.00@cid35.00 [150.00-1750.00]"),
            scan(2, "+ p d Full ms2 620.00@cid35.00 [150.00-1300.00]"),
        ];
        assert_eq!(zoom_row(&rows, 1), Some(0));
        assert_eq!(zoom_row(&rows, 2), Some(0));
        assert_eq!(zoom_row(&rows, 3), None);
        assert_eq!(zoom_row(&rows, 0), None);
    }
}
