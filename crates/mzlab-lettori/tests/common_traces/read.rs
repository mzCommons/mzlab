//! How the tests open the invented files and look at their traces.
use mzlab_core::error::Result;
use mzlab_core::mzml::ChromKind;
use mzlab_core::readers::{FileSet, Limits, Member, Reader};

pub fn open_all(files: &[(&str, &[u8])]) -> Result<Box<dyn Reader>> {
    let member = |(name, b): &(&str, &[u8])| Member {
        name: name.to_string(),
        dim: b.len() as u64,
        data: Box::new(b.to_vec()),
        sha1: None,
    };
    let members = files.iter().map(member).collect();
    mzlab_lettori::open(FileSet { members }, &Limits::sito())
}

pub fn open(name: &str, b: &[u8]) -> Result<Box<dyn Reader>> {
    open_all(&[(name, b)])
}

/// The names, kinds and units of the traces.
pub fn listed(r: &mut dyn Reader, c: usize) -> Vec<(String, ChromKind, String)> {
    let all = r.chromatograms(c).unwrap().into_iter();
    all.map(|t| (t.id, t.tipo, t.unita)).collect()
}

pub fn is(found: &[(String, ChromKind, String)], said: &[(&str, ChromKind, &str)]) {
    let found: Vec<_> = (found.iter())
        .map(|t| (t.0.as_str(), t.1, t.2.as_str()))
        .collect();
    assert_eq!(found, said);
}

pub fn points(r: &mut dyn Reader, c: usize, id: &str) -> (Vec<f64>, Vec<f64>) {
    let t = r.chromatogram(c, id).unwrap();
    (t.time, t.intensity)
}

pub fn lost(r: &mut dyn Reader, c: usize) -> usize {
    r.losses(c).unwrap().detectors
}
