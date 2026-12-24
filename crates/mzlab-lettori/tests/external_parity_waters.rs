#![cfg(feature = "waters")]
//! The site reads a Waters MassLynx `.raw` folder through the engine's external reader (`mzlab_wasm::external::ExternalReader`) over a session of the
//! `waters` module, as it reads a Thermo `.raw` (`external_parity.rs`); the app and the CLI link the reader. Both must write the same mzML, the same rows
//! of the `.mzidx` and the same MRM traces, byte for byte. On the synthetic folder of `common_waters` (invented numbers), so it runs in CI.
#![allow(clippy::indexing_slicing)]

use mzlab_core::readers::{Limits, Reader};
use mzlab_core::{mzidx_reader, readers_mzml, Result};
use mzlab_lettori_wasm::session::Sessions;
use mzlab_wasm::external::{ExternalReader, Module};

mod common_waters;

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
    fn scan_header(&mut self, c: usize, k: usize) -> Result<String> { self.s.scan_header(self.h, c, k) }
    fn chromatograms(&mut self, c: usize) -> Result<String> { self.s.chromatograms(self.h, c) }
    fn chromatogram(&mut self, c: usize, id: &str) -> Result<String> { self.s.chromatogram(self.h, c, id) }
    fn method(&mut self, c: usize) -> Result<String> { self.s.method(self.h, c) }
    fn file_header(&mut self, c: usize) -> Result<String> { self.s.file_header(self.h, c) }
}

fn open() -> Box<dyn Reader> {
    mzlab_lettori::open_bare(common_waters::synthetic_set(), &Limits::sito())
        .unwrap_or_else(|e| panic!("{}", e.key))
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

/// Every chromatogram (id, times and intensities) as text: the MRM functions reach the page as traces.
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

/// The site receives the files of a folder in the order the browser lists them: it must not change what is written.
#[test]
fn the_order_of_the_members_does_not_change_the_mzml() {
    let mut set = common_waters::synthetic_set();
    set.members.reverse();
    let mut other = mzlab_lettori::open_bare(set, &Limits::sito()).unwrap();
    let (a, b) = (mzml(&mut *other), mzml(&mut *open()));
    assert!(
        a.matches("<sourceFile ").count() > 1,
        "more than one member"
    );
    assert!(a == b, "the mzML depends on the order of the members");
}

#[test]
fn a_masslynx_folder_is_the_same_through_the_session() {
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
    let (ta, td) = (traces(&mut ext), traces(&mut *direct));
    assert_eq!(ta, td, "the chromatograms differ");
    assert!(
        ta.contains("SRM SIC Q1=200.1 Q3=100.2 polarity=negative function=2"),
        "the MRM function is a trace: {ta}"
    );
    assert!(
        a.contains("<spectrumList count=\"3\""),
        "the three scans of the MS function"
    );
}
