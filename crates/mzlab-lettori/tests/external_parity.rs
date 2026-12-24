#![cfg(feature = "thermo")]
//! The site reads a Thermo `.raw` through the engine's external reader (`mzlab_wasm::external::ExternalReader`) over a session of the `thermo`
//! module; the app and the CLI link the reader. Both must write the same mzML and the same rows of the `.mzidx`, byte for byte: the precursors, the
//! activation, the isolation window, the maker's totals and the trailer of every scan cross the session (`transport::encode_extra`).
//! On synthetic files only (invented numbers), so it runs in CI; `mzlab-lettori-wasm/tests/external_thermo.rs` does the same on real files.
#![allow(clippy::indexing_slicing)]

use mzlab_core::readers::{FileSet, Limits, Member, Reader};
use mzlab_core::{mzidx_reader, readers_mzml, Result};
use mzlab_lettori_wasm::session::Sessions;
use mzlab_wasm::external::{ExternalReader, Module};

mod common;
mod common_thermo_hr;

/// The session of the module as the `Module` the engine sees (what `JsModule` does through the JS functions).
struct ViaSession {
    s: Sessions,
    h: u32,
}

#[rustfmt::skip]
impl Module for ViaSession {
    fn samples(&mut self) -> Result<String> { self.s.samples(self.h) }
    fn protocol(&mut self) -> Result<u32> { Ok(mzlab_core::transport::PROTOCOLLO) }
    fn index(&mut self, c: usize) -> Result<Vec<u8>> { self.s.index(self.h, c) }
    fn scan(&mut self, c: usize, k: usize) -> Result<Vec<u8>> { self.s.scan(self.h, c, k) }
    fn scan_extra(&mut self, c: usize, k: usize) -> Result<Vec<u8>> { self.s.scan_extra(self.h, c, k) }
    fn row_extra(&mut self, c: usize, k: usize) -> Result<Vec<u8>> { self.s.row_extra(self.h, c, k) }
    fn scan_profile(&mut self, c: usize, k: usize) -> Result<Option<Vec<u8>>> { self.s.scan_profile(self.h, c, k) }
    fn scan_header(&mut self, c: usize, k: usize) -> Result<String> { self.s.scan_header(self.h, c, k) }
    fn chromatograms(&mut self, c: usize) -> Result<String> { self.s.chromatograms(self.h, c) }
    fn chromatogram(&mut self, c: usize, id: &str) -> Result<String> { self.s.chromatogram(self.h, c, id) }
    fn method(&mut self, c: usize) -> Result<String> { self.s.method(self.h, c) }
    fn file_header(&mut self, c: usize) -> Result<String> { self.s.file_header(self.h, c) }
}

fn set(b: &[u8]) -> FileSet {
    FileSet {
        members: vec![Member {
            name: "a.raw".into(),
            dim: b.len() as u64,
            data: Box::new(b.to_vec()),
            sha1: None,
        }],
    }
}

fn mzml(l: &mut dyn Reader) -> String {
    let mut o = Vec::new();
    readers_mzml::write(l, 0, &mut o, &mut |_, _| {}).unwrap();
    String::from_utf8(o).unwrap()
}

fn rows(l: &mut dyn Reader) -> String {
    let mut t = mzidx_reader::righe(l, 0).unwrap();
    let index = l.index(0).unwrap().to_vec();
    mzidx_reader::rows_json(&mut t, &index)
}

/// The profile points of every scan that keeps them apart from its peaks, as text with the name of the scan.
fn profiles(l: &mut dyn Reader) -> Vec<Option<String>> {
    let n = l.index(0).unwrap().len();
    (0..n)
        .map(|k| {
            let s = l.scan_profile(0, k).unwrap()?;
            Some(format!(
                "{} {} {:?} {:?}",
                s.id, s.filter, s.mz, s.intensity
            ))
        })
        .collect()
}

/// The mzML and the rows of the index of `b`, through the session and from the linked reader: equal, and returned.
fn both(b: &[u8]) -> (String, String) {
    let mut direct = mzlab_lettori::open_bare(set(b), &Limits::sito()).unwrap();
    let mut s = Sessions::default();
    let h = s.insert(mzlab_lettori::open_bare(set(b), &Limits::sito()).unwrap());
    let mut ext = ExternalReader::new(ViaSession { s, h }).unwrap();
    let (a, d) = (mzml(&mut ext), mzml(&mut *direct));
    assert!(
        a == d,
        "the mzML differs: {} and {} bytes",
        a.len(),
        d.len()
    );
    let (ra, rd) = (rows(&mut ext), rows(&mut *direct));
    assert!(ra == rd, "the rows of the index differ");
    let (pa, pd) = (profiles(&mut ext), profiles(&mut *direct));
    assert!(pa == pd, "the profile kept beside the centroids differs");
    (a, ra)
}

#[test]
fn an_orbitrap_dda_run_is_the_same_through_the_session() {
    let d = common_thermo_hr::folder("external_parity");
    let p = d.join("dda.raw");
    common_thermo_hr::generate(
        &p,
        &[
            "--scans",
            "60",
            "--peaks",
            "50",
            "--ms2",
            "4",
            "--ms2-peaks",
            "20",
            "--dda",
        ],
    );
    let b = std::fs::read(&p).unwrap();
    std::fs::remove_dir_all(&d).ok();
    let mut l = mzlab_lettori::open_bare(set(&b), &Limits::sito()).unwrap();
    let kept = profiles(&mut *l).iter().flatten().count();
    assert!(
        kept > 0,
        "the MS1 scans keep a profile for `both` to compare"
    );
    let (mzml, rows) = both(&b);
    // what the session used to lose: the activation of the file (not a fixed CID), the offsets of the window, the trailer of the scan
    assert!(mzml.contains("MS:1000422"), "HCD activation");
    assert!(!mzml.contains("MS:1000133"), "no CID in an HCD run");
    assert!(
        mzml.contains("MS:1000828") && mzml.contains("MS:1000829"),
        "window offsets"
    );
    assert!(mzml.contains("opentfraw.resolution"), "trailer userParams");
    assert!(rows.contains("HCD"), "the activation in the rows");
}

#[test]
fn a_tsq_srm_run_is_the_same_through_the_session() {
    for version in [57, 63] {
        both(&common::thermo::Raw::tsq(version, 12).bytes());
    }
}
