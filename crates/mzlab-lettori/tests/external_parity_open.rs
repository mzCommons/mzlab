#![cfg(all(feature = "aperti", feature = "bruker"))]
//! One rule for the intensities a file stores as 64-bit numbers (`Spectrum::narrow`): the mzML has them as 32-bit ones when these hold every value of the
//! scan. The app and the CLI (the reader linked) and the site (the external reader over a session of the module) write the same bytes. Invented numbers.
#![allow(clippy::indexing_slicing)]

use mzlab_core::readers::{FileSet, Limits, Member, Reader};
use mzlab_core::{readers_mzml, Result};
use mzlab_lettori_wasm::session::Sessions;
use mzlab_wasm::external::{ExternalReader, Module};
use std::io::Write;

mod common;
mod common_sqlite;
use common::{andi, mzxml, Cod};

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

fn gz(b: &[u8]) -> Vec<u8> {
    let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    e.write_all(b).unwrap();
    e.finish().unwrap()
}

type Files = Vec<(&'static str, Vec<u8>)>;

fn set(files: &Files) -> FileSet {
    let members = files.iter().map(|(name, b)| Member {
        name: (*name).into(),
        dim: b.len() as u64,
        data: Box::new(b.clone()),
        sha1: None,
    });
    FileSet {
        members: members.collect(),
    }
}

fn mzml(l: &mut dyn Reader) -> String {
    let mut o = Vec::new();
    readers_mzml::write(l, 0, &mut o, &mut |_, _| {}).unwrap();
    String::from_utf8(o).unwrap()
}

/// The two mzML are the same, and the number of scans whose intensities are 32-bit and 64-bit in it.
fn widths(files: &Files) -> (usize, usize) {
    let mut direct = mzlab_lettori::open(set(files), &Limits::sito()).unwrap();
    let mut s = Sessions::default();
    let h = s.insert(mzlab_lettori::open_bare(set(files), &Limits::sito()).unwrap());
    let mut site = ExternalReader::new(ViaSession { s, h }).unwrap();
    let (a, d) = (mzml(&mut site), mzml(&mut *direct));
    assert!(a == d, "{}: the mzML differs", files[0].0);
    let n = direct.index(0).unwrap().len();
    let wide = (0..n)
        .filter(|&k| direct.scan(0, k).unwrap().wide.is_some())
        .count();
    let spectra = a.split("<spectrum ").skip(1);
    let is_wide = |x: &str| {
        let array = x
            .split("<binaryDataArray ")
            .find(|b| b.contains("MS:1000515"));
        array.unwrap().contains("MS:1000523")
    };
    assert_eq!(spectra.filter(|x| is_wide(x)).count(), wide);
    (n - wide, wide)
}

/// Whole counts, and the same with a value that no 32-bit number holds in the first scan.
fn both(of: impl Fn(f64) -> Files) {
    let (narrow, wide) = widths(&of(0.0));
    assert!(narrow > 1 && wide == 0, "whole: {narrow} {wide}");
    assert_eq!(widths(&of(0.1)), (narrow - 1, 1));
}

#[test]
fn a_64_bit_mzxml() {
    both(|more| {
        let mut run = mzxml::run();
        run[0].it[0] += more;
        vec![("a.mzXML", mzxml::mzxml(&run, mzxml::FLAT))]
    });
}

#[test]
fn a_64_bit_mzdata() {
    both(|more| {
        let data = |v: &[f64]| {
            let b: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
            let (n, b) = (v.len(), common::b64(&b));
            format!("<data precision=\"64\" endian=\"little\" length=\"{n}\">{b}</data>")
        };
        let spectrum = |k: u32| {
            let it = [10.0 + if k == 1 { more } else { 0.0 }, 20.0, 30.0];
            let (mz, it) = (data(&[100.25, 200.5, 300.75]), data(&it));
            format!("<spectrum id=\"{k}\"><spectrumDesc><spectrumSettings><spectrumInstrument msLevel=\"1\"><cvParam cvLabel=\"psi\" accession=\"PSI:1000038\" name=\"TimeInMinutes\" value=\"0.{k}\"/></spectrumInstrument></spectrumSettings></spectrumDesc><mzArrayBinary>{mz}</mzArrayBinary><intenArrayBinary>{it}</intenArrayBinary></spectrum>")
        };
        let all: String = (1..=3).map(spectrum).collect();
        let text = format!("<?xml version=\"1.0\"?><mzData version=\"1.05\"><description/><spectrumList count=\"3\">{all}</spectrumList></mzData>");
        vec![("a.mzData", text.into_bytes())]
    });
}

#[test]
fn an_andi_file_of_doubles() {
    both(|more| {
        let doubles = andi::Run {
            kind_it: 6,
            ..andi::FLAT_RUN
        };
        let points = |k: usize| {
            let mut p = andi::points(k);
            p[0].1 += if k == 0 { more } else { 0.0 };
            p
        };
        let b = andi::andi_ms_with(&doubles, andi::SCANS, points, true);
        vec![("a.cdf", b)]
    });
}

/// Counts above 2^24, the first of them one that a 32-bit number holds.
#[test]
fn a_timstof_folder() {
    both(|more| {
        let (tdf, bin) = common_sqlite::pasef::folder_strong((1 << 25) + u32::from(more != 0.0));
        vec![("x.d/analysis.tdf", tdf), ("x.d/analysis.tdf_bin", bin)]
    });
}

#[test]
fn an_mzml_in_a_gz() {
    both(|more| {
        let mut run = common::scans();
        run[0].intensities[0] += more;
        let b = common::mzml_di(&run, Cod::Piano, None);
        vec![("a.mzML.gz", gz(&b))]
    });
}
