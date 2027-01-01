#![cfg(feature = "waters")]
//! The site reads a Waters MassLynx `.raw` folder through the engine's external reader (`mzlab_wasm::external::ExternalReader`) over a session of the
//! `waters` module, as it reads a Thermo `.raw` (`external_parity.rs`); the app and the CLI link the reader. Both must write the same mzML, the same rows
//! of the `.mzidx` and the same MRM traces, byte for byte. On the synthetic folder of `common_waters` (invented numbers), so it runs in CI.
#![allow(clippy::indexing_slicing)]

#[path = "shared/reader_text.rs"]
mod reader_text;

use mzlab_core::readers::{Limits, Reader};
use mzlab_core::{readers_mzml, Result};
use mzlab_lettori_wasm::session::Sessions;
use mzlab_wasm::external::{ExternalReader, Module};
use reader_text::{rows, traces};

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
    fn missing(&mut self, c: usize) -> Result<u32> { Ok(self.s.missing(self.h, c)? as u32) }
    fn declared(&mut self, c: usize) -> Result<Option<u32>> { Ok(Some(self.s.declared(self.h, c)? as u32)) }
    fn cause(&mut self, c: usize) -> Result<String> { self.s.cause(self.h, c) }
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

/// A folder without its calibration is a partial read in the site as in the app: same cause, same counts, same read report.
#[test]
fn a_folder_without_its_header_is_said_the_same_through_the_session() {
    let bare = || {
        let mut set = common_waters::synthetic_set();
        set.members.retain(|m| !m.name.ends_with("_HEADER.TXT"));
        mzlab_lettori::open_bare(set, &Limits::sito()).unwrap_or_else(|e| panic!("{}", e.key))
    };
    let mut direct = bare();
    let mut s = Sessions::default();
    let h = s.insert(bare());
    let mut ext = ExternalReader::new(ViaSession { s, h }).unwrap();
    let (a, d) = (ext.losses(0).unwrap(), direct.losses(0).unwrap());
    assert_eq!(d.cause, "warn.waters.noCalibration");
    assert!(d.partial());
    assert_eq!(a, d);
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

/// The drift times of the points pass through the session too, where the spectra of a folder are packed with an extra of their own.
#[test]
fn an_ion_mobility_folder_is_the_same_through_the_session() {
    for packed in [false, true] {
        let open = || {
            let set = common_waters::file_set(common_waters::drift_folder(packed, true));
            mzlab_lettori::open_bare(set, &Limits::sito()).unwrap()
        };
        let mut s = Sessions::default();
        let h = s.insert(open());
        let mut ext = ExternalReader::new(ViaSession { s, h }).unwrap();
        let (a, d) = (mzml(&mut ext), mzml(&mut *open()));
        assert_eq!(d.matches("\"MS:1003007\"").count(), 3);
        assert!(a == d, "{} and {} bytes", a.len(), d.len());
        assert!(rows(&mut ext) == rows(&mut *open()));
    }
}
