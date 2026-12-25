#![cfg(feature = "shimadzu")]
//! The site reads a Shimadzu `.qgd` / `.lcd` through the engine's external reader (`mzlab_wasm::external::ExternalReader`) over a session of the `shimadzu` module,
//! as it reads a Thermo `.raw` (`external_parity.rs`); the app and the CLI link the reader. Both must write the same mzML, the same rows of the `.mzidx` and the
//! same chromatograms, byte for byte. On the synthetic containers of `common::shimadzu` (invented numbers), so it runs in CI.
#![allow(clippy::indexing_slicing)]

use mzlab_core::readers::{FileSet, Limits, Member, Reader};
use mzlab_core::{mzidx_reader, readers_mzml, Result};
use mzlab_lettori_wasm::session::Sessions;
use mzlab_wasm::external::{ExternalReader, Module};

mod common;
use common::shimadzu::*;
use common::shimadzu_ittof::{lcd_ittof, lcd_ittof_of, MS};
use common::shimadzu_pda::pda;
use common::shimadzu_profile::lcd2020_profiles;
use common::shimadzu_qtof::*;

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
    fn dad_map(&mut self, c: usize) -> Result<Option<String>> { self.s.dad_map(self.h, c) }
    fn dad_data(&mut self, c: usize) -> Result<Option<Vec<u8>>> { self.s.dad_data(self.h, c) }
    fn method(&mut self, c: usize) -> Result<String> { self.s.method(self.h, c) }
    fn file_header(&mut self, c: usize) -> Result<String> { self.s.file_header(self.h, c) }
}

fn open(name: &str, b: &[u8]) -> Box<dyn Reader> {
    let set = FileSet {
        members: vec![Member {
            name: name.into(),
            dim: b.len() as u64,
            data: Box::new(b.to_vec()),
            sha1: None,
        }],
    };
    mzlab_lettori::open_bare(set, &Limits::sito()).unwrap_or_else(|e| panic!("{}", e.key))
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

/// Every chromatogram (id, times and intensities) as text: the MRM channels reach the page as traces.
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

/// The container read directly and through the session: mzML, rows and traces are the same; returns the mzML and the traces.
fn same(name: &str, b: &[u8]) -> (String, String) {
    let mut direct = open(name, b);
    let mut s = Sessions::default();
    let h = s.insert(open(name, b));
    let mut ext = ExternalReader::new(ViaSession { s, h }).unwrap();
    let (a, d) = (mzml(&mut ext), mzml(&mut *direct));
    assert!(
        a == d,
        "{name}: the mzML differs: {} and {} bytes",
        a.len(),
        d.len()
    );
    assert!(
        rows(&mut ext) == rows(&mut *direct),
        "{name}: the rows of the index differ"
    );
    let (ta, td) = (traces(&mut ext), traces(&mut *direct));
    assert_eq!(ta, td, "{name}: the chromatograms differ");
    let map = |l: &mut dyn Reader| l.dad_map(0).unwrap();
    assert_eq!(
        map(&mut ext),
        map(&mut *direct),
        "{name}: the UV map differs"
    );
    (a, ta)
}

#[test]
fn a_gc_ms_qgd_is_the_same_through_the_session() {
    let (a, t) = same("a.qgd", &qgd(6));
    assert!(a.contains("<spectrumList count=\"11\""), "scans and SIM");
    assert!(t.starts_with("TIC "), "{t}");
}

#[test]
fn a_gc_ms_qgd_with_mrm_is_the_same_through_the_session() {
    let (_, t) = same("m.qgd", &qgd_mrm(4));
    assert!(t.contains("SRM SIC"), "the MRM channels are traces: {t}");
}

#[test]
fn an_lc_ms_lcd_is_the_same_through_the_session() {
    let (a, _) = same("a.lcd", &lcd2020(3));
    assert!(a.contains("<spectrumList count=\"6\""));
}

#[test]
fn the_profile_scans_of_an_lcd_are_the_same_through_the_session() {
    let (a, _) = same("p.lcd", &lcd2020_profiles(5, 0.0));
    assert_eq!(a.matches("name=\"profile spectrum\"").count(), 5);
}

#[test]
fn a_triple_quadrupole_lcd_is_the_same_through_the_session() {
    let (_, t) = same("q.lcd", &lcd_tlm(5));
    assert!(t.contains("SRM SIC Q1=176.1 Q3=159.1"), "{t}");
}

#[test]
fn a_qtof_lcd_is_the_same_through_the_session() {
    let (a, t) = same("t.lcd", &lcd_qtof_run(RUN));
    assert!(a.contains("<spectrumList count=\"8\""));
    assert!(t.starts_with("TIC "), "{t}");
}

#[test]
fn an_it_tof_lcd_is_the_same_through_the_session() {
    let (a, t) = same("i.lcd", &lcd_ittof(4));
    assert!(a.contains("<spectrumList count=\"12\""));
    assert!(t.starts_with("TIC "), "{t}");
}

#[test]
fn the_uv_of_an_lcd_is_the_same_through_the_session() {
    let ittof = lcd_ittof_of(3, &[MS], pda(5), "");
    for b in [lcd2020_with(3, pda(5)), lcd_qtof_with(RUN, pda(5)), ittof] {
        let (_, t) = same("u.lcd", &b);
        assert!(t.contains("DAD TWC "), "{t}");
        assert!(open("u.lcd", &b).dad_map(0).unwrap().is_some());
    }
}
