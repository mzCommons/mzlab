#![cfg(feature = "bruker")]
//! The site reads a Bruker timsTOF `.d` through the engine's external reader (`mzlab_wasm::external::ExternalReader`) over a session of the `bruker`
//! module; the app and the CLI link the reader. Both must write the same mzML, the same rows of the `.mzidx` and the same chromatograms, byte for byte.
//! On the synthetic DDA-PASEF folder of `common_sqlite::pasef` (invented numbers), so it runs in CI.
#![allow(clippy::indexing_slicing)]

use mzlab_core::readers::{FileSet, Limits, Member, Reader};
use mzlab_core::{mzidx_reader, readers_mzml, Result};
use mzlab_lettori_wasm::session::Sessions;
use mzlab_wasm::external::{ExternalReader, Module};

mod common_sqlite;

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
    fn scan_header(&mut self, c: usize, k: usize) -> Result<String> { self.s.scan_header(self.h, c, k) }
    fn chromatograms(&mut self, c: usize) -> Result<String> { self.s.chromatograms(self.h, c) }
    fn chromatogram(&mut self, c: usize, id: &str) -> Result<String> { self.s.chromatogram(self.h, c, id) }
    fn method(&mut self, c: usize) -> Result<String> { self.s.method(self.h, c) }
    fn file_header(&mut self, c: usize) -> Result<String> { self.s.file_header(self.h, c) }
}

fn set((tdf, bin): (Vec<u8>, Vec<u8>)) -> FileSet {
    let m = |n: &str, b: Vec<u8>| Member {
        name: format!("x.d/{n}"),
        dim: b.len() as u64,
        data: Box::new(b),
        sha1: None,
    };
    FileSet {
        members: vec![m("analysis.tdf", tdf), m("analysis.tdf_bin", bin)],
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

/// Every chromatogram (id, times and intensities) as text.
fn traces(l: &mut dyn Reader) -> String {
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

#[test]
fn a_pasef_folder_is_the_same_through_the_session() {
    same_through_the_session(common_sqlite::pasef::folder(1, 200, 100));
}

#[test]
fn a_folder_with_mobility_is_the_same_through_the_session() {
    let mzml = same_through_the_session(common_sqlite::pasef::folder_mobility(1, 4000, 1200, 2));
    assert_eq!(mzml.matches("MS:1003008").count(), 121);
}

/// The mzML, which both ways give.
fn same_through_the_session(folder: (Vec<u8>, Vec<u8>)) -> String {
    let open = || {
        mzlab_lettori::open_bare(set(folder.clone()), &Limits::sito())
            .unwrap_or_else(|e| panic!("{}", e.key))
    };
    let mut direct = open();
    let mut s = Sessions::default();
    let h = s.insert(open());
    let mut ext = ExternalReader::new(ViaSession { s, h }).unwrap();
    let (a, d) = (mzml(&mut ext), mzml(&mut *direct));
    assert!(
        a == d,
        "the mzML differs: {} and {} bytes",
        a.len(),
        d.len()
    );
    assert!(
        rows(&mut ext) == rows(&mut *direct),
        "the rows of the index differ"
    );
    assert_eq!(
        traces(&mut ext),
        traces(&mut *direct),
        "the chromatograms differ"
    );
    assert!(
        a.contains("<precursor>"),
        "the MS2 frames carry their precursors"
    );
    a
}

/// The folder the browser test `tests_e2e/e2e_bruker_native.py` loads is this one, committed (a few kB): it must not drift from the builder.
/// To rewrite it: `MZLAB_WRITE_FIXTURE=1 cargo test -p mzlab-lettori --test external_parity_bruker`.
#[test]
fn the_browser_fixture_is_the_synthetic_folder() {
    let (tdf, bin) = common_sqlite::pasef::folder(1, 200, 100);
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests_e2e/fixtures/bruker_pasef/x.d");
    if std::env::var_os("MZLAB_WRITE_FIXTURE").is_some() {
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("analysis.tdf"), &tdf).unwrap();
        std::fs::write(dir.join("analysis.tdf_bin"), &bin).unwrap();
    }
    assert!(
        std::fs::read(dir.join("analysis.tdf")).unwrap() == tdf,
        "analysis.tdf drifted"
    );
    assert!(
        std::fs::read(dir.join("analysis.tdf_bin")).unwrap() == bin,
        "analysis.tdf_bin drifted"
    );
}
