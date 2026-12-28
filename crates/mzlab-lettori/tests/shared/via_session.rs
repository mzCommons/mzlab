//! Shared: a damaged file read through a session of the module (the site) against the linked reader (app, CLI). What the read lost must be told with the
//! same numbers whether the scans not read keep a row or not, and the mzML must be the same bytes: it carries those numbers.
#![allow(dead_code)]

use mzlab_core::readers::Reader;
use mzlab_core::Result;
use mzlab_lettori_wasm::session::Sessions;
use mzlab_wasm::external::{ExternalReader, Module};

pub struct ViaSession {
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
    fn missing(&mut self, c: usize) -> Result<u32> { self.s.missing(self.h, c).map(|n| n as u32) }
    fn declared(&mut self, c: usize) -> Result<Option<u32>> { self.s.declared(self.h, c).map(|n| Some(n as u32)) }
    fn cause(&mut self, c: usize) -> Result<String> { self.s.cause(self.h, c) }
}

pub fn through(l: Box<dyn Reader>) -> ExternalReader<ViaSession> {
    let mut s = Sessions::default();
    let h = s.insert(l);
    ExternalReader::new(ViaSession { s, h }).unwrap()
}

/// `open` gives the damaged file; the site and the linked reader must lose the same, at the opening and after a whole read (which can find more damage).
pub fn loses_the_same(open: impl Fn() -> Box<dyn Reader>) {
    let mzml = |l: &mut dyn Reader| {
        let mut o = Vec::new();
        mzlab_core::readers_mzml::write(l, 0, &mut o, &mut |_, _| {}).unwrap();
        o
    };
    let (mut direct, mut site) = (open(), through(open()));
    let told = |l: &mut dyn Reader| {
        let x = l.losses(0).unwrap();
        (x.declared, x.read, x.cause, x.partial())
    };
    let rows = direct.index(0).unwrap().len();
    assert_eq!(told(&mut site), told(&mut *direct), "{rows} rows");
    let (a, b) = (mzml(&mut *direct), mzml(&mut site));
    assert!(a == b, "the site writes another mzML ({rows} rows)");
    let all = told(&mut *direct);
    assert!(all.3, "the file is damaged: {all:?}");
    assert_eq!(told(&mut site), all, "{rows} rows, after the read");
}
