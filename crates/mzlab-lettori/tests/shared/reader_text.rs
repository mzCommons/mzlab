//! Shared: what a reader gives, as text: its mzML, the rows of its scans, its traces.
#![allow(dead_code)]

use mzlab_core::mzidx_reader;
use mzlab_core::readers::Reader;

pub fn mzml(l: &mut dyn Reader) -> String {
    let mut o = Vec::new();
    mzlab_core::readers_mzml::write(l, 0, &mut o, &mut |_, _| {}).unwrap();
    String::from_utf8(o).unwrap()
}

pub fn rows(l: &mut dyn Reader) -> String {
    let mut t = mzidx_reader::righe(l, 0).unwrap();
    let index = l.index(0).unwrap().to_vec();
    mzidx_reader::rows_json(&mut t, &index)
}

/// Every chromatogram (id, times and intensities) as text: the MRM functions reach the page as traces.
pub fn traces(l: &mut dyn Reader) -> String {
    let ids: Vec<String> = l
        .chromatograms(0)
        .unwrap()
        .iter()
        .map(|c| c.id.clone())
        .collect();
    ids.iter()
        .map(|id| {
            let c = l.chromatogram(0, id).unwrap();
            format!("{id} {:?} {:?}", c.time, c.intensity)
        })
        .collect::<Vec<_>>()
        .join("\n")
}
