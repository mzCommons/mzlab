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

/// The page reads the ion mobility of a folder through the module (`Sessions::frame`), the app and the CLI from the reader: the same points of each scan.
#[test]
fn the_mobility_of_each_scan_is_the_same_through_the_session() {
    use mzlab_core::source::{ReaderSource, Scansioni};
    let open = || {
        let folder = common_sqlite::pasef::folder_mobility(1, 400, 120, 2);
        mzlab_lettori::open_bare(set(folder), &Limits::sito())
            .unwrap_or_else(|e| panic!("{}", e.key))
    };
    let mut direct = open();
    let mut s = Sessions::default();
    let h = s.insert(open());
    let n = direct.index(0).unwrap().len();
    let mut frames = mzlab_core::mobility_frames::Frames(|k| s.frame(h, 0, k));
    let mut of_reader = ReaderSource {
        l: &mut *direct,
        c: 0,
    };
    let mut points = 0;
    for k in 0..n {
        let row = mzlab_core::idxread::Scan {
            k: Some(k),
            ..Default::default()
        };
        let (a, b) = (
            frames.mobility_points(&row).unwrap().expect("a mobility"),
            of_reader
                .mobility_points(&row)
                .unwrap()
                .expect("a mobility"),
        );
        assert_eq!((a.mz, a.y, a.mob, a.unit), (b.mz, b.y, b.mob, b.unit));
        points += 1;
    }
    assert!(points > 10, "{points}");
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

/// The folder the browser test `tests_e2e/e2e_bruker_native.py` and `e2e_mobility_map.py` load is this one, committed (a few kB): it must not drift from the builder.
/// To rewrite it: `MZLAB_WRITE_FIXTURE=1 cargo test -p mzlab-lettori --test external_parity_bruker`.
#[test]
fn the_browser_fixture_is_the_synthetic_folder() {
    let (tdf, bin) = common_sqlite::pasef::folder_mobility(1, 200, 100, 2);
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
