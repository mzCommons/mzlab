//! A numpress mzML with one chromatogram that does not decode keeps its spectra and its other chromatograms, and the damaged one is counted: the same
//! from the linked reader (app, CLI) and through a session of the module (site). Invented numbers.
#![cfg(feature = "aperti")]

mod common;

use common::*;
use mzlab_core::numpress::Np;
use mzlab_core::readers::{Losses, Reader, SPECTRUM_DAMAGED, TRACES_ONLY};
use mzlab_core::{mzidx_reader, readers_mzml, Result};
use mzlab_lettori_wasm::session::Sessions;
use mzlab_wasm::external::{ExternalReader, Module};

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
    fn missing(&mut self, c: usize) -> Result<u32> { self.s.missing(self.h, c).map(|n| n as u32) }
    fn cause(&mut self, c: usize) -> Result<String> { self.s.cause(self.h, c) }
}

/// A run with its TIC and a second trace; the arrays of the TIC do not decode when `damaged`.
fn run(damaged: bool) -> Vec<u8> {
    let np = Cod::Np {
        intensities: Np::Slof,
        zlib: false,
    };
    let text = String::from_utf8(mzml_di(&scans(), np, None)).unwrap();
    let (start, end) = ("<chromatogram index=\"0\"", "</chromatogram>");
    let a = text.find(start).unwrap();
    let b = a + text[a..].find(end).unwrap() + end.len();
    let tic = &text[a..b];
    let id = tic
        .split(" id=\"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap();
    let other = tic.replacen("index=\"0\"", "index=\"1\"", 1).replacen(
        &format!(" id=\"{id}\""),
        " id=\"Pump\"",
        1,
    );
    let tic = if damaged {
        tic.replacen("<binary>", "<binary>!!!!", 1)
    } else {
        tic.to_string()
    };
    let whole = format!("{}{tic}{other}{}", &text[..a], &text[b..]);
    whole
        .replacen(
            "<chromatogramList count=\"1\"",
            "<chromatogramList count=\"2\"",
            1,
        )
        .into_bytes()
}

fn mzml(l: &mut dyn Reader) -> String {
    let mut o = Vec::new();
    readers_mzml::write(l, 0, &mut o, &mut |_, _| {}).unwrap();
    String::from_utf8(o).unwrap()
}

fn via_session(b: Vec<u8>) -> ExternalReader<ViaSession> {
    let mut s = Sessions::default();
    let h = s.insert(open(b));
    ExternalReader::new(ViaSession { s, h }).unwrap()
}

#[test]
fn a_damaged_chromatogram_leaves_the_spectra_and_the_others() {
    let n = scans().len();
    let whole = mzml(&mut *open(run(false)));
    assert_eq!(whole.matches("<chromatogram ").count(), 2);
    let mut direct = open(run(true));
    let got = mzml(&mut *direct);
    assert_eq!(got.matches("<spectrum ").count(), n);
    assert_eq!(got.matches("<chromatogram ").count(), 1);
    assert!(got.contains(" id=\"Pump\""));
    let spectra = |t: &str| t[..t.find("<chromatogramList").unwrap()].to_string();
    assert!(spectra(&whole) == spectra(&got), "the spectra changed");
    let lost = direct.losses(0).unwrap();
    assert_eq!(lost, Losses::complete(n).with_traces(1));
    assert_eq!((lost.cause, lost.partial()), (SPECTRUM_DAMAGED, true));
    assert_eq!((lost.shown(), lost.shown_cause()), (1, TRACES_ONLY));

    let mut site = via_session(run(true));
    assert!(mzml(&mut site) == got, "the site writes another mzML");
    assert_eq!(site.losses(0).unwrap(), lost);
}

/// The index asks for every trace, so the first read of the file says the damage, without a conversion.
#[test]
fn the_index_counts_the_damaged_chromatogram() {
    for damaged in [false, true] {
        let mut direct = open(run(damaged));
        let mut site = via_session(run(damaged));
        let rows = mzidx_reader::righe(&mut *direct, 0).unwrap().rows_json();
        assert_eq!(rows, mzidx_reader::righe(&mut site, 0).unwrap().rows_json());
        let lost = Losses::complete(scans().len()).with_traces(usize::from(damaged));
        assert_eq!(direct.losses(0).unwrap(), lost);
        assert_eq!(site.losses(0).unwrap(), lost);
    }
}
