//! `Routes::scaninfo` (`/api/scaninfo`) on a reader-backed index must route through `Reader::scan_header` without decoding peak arrays
//! (`Reader::scan`), preserving native fields like `thermo:noise*` and `opentfraw.reaction.*` (`#4932`).
#![allow(clippy::unwrap_used)]

use mzlab_core::error::Result;
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_core::json::{self, Value};
use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::mzml::{Chromatogram, Spectrum};
use mzlab_core::mzmlwrite::{Header, MzmlWriter};
use mzlab_core::readers::{ChromatogramEntry, Field, Format, Reader, Sample, ScanEntry};
use mzlab_core::readers_mzml;
use mzlab_core::routes::Routes;

struct HeaderOnlyReader {
    samples: Vec<Sample>,
    entries: Vec<ScanEntry>,
}

impl Reader for HeaderOnlyReader {
    fn format(&self) -> Format {
        Format::Altro("mock")
    }
    fn samples(&self) -> &[Sample] {
        &self.samples
    }
    fn index(&mut self, _c: usize) -> Result<&[ScanEntry]> {
        Ok(&self.entries)
    }
    fn scan(&mut self, _c: usize, k: usize) -> Result<Spectrum> {
        panic!("scaninfo must not decode peaks for scan {k}");
    }
    fn scan_header(&mut self, _c: usize, k: usize) -> Result<Vec<Field>> {
        Ok(vec![
            Field {
                name: "thermo:noise".into(),
                valore: format!("{}", 12.5 + k as f64),
                unita: None,
                cv: None,
            },
            Field {
                name: "opentfraw.reaction.activation".into(),
                valore: "hcd".into(),
                unita: None,
                cv: None,
            },
        ])
    }
    fn chromatograms(&mut self, _c: usize) -> Result<Vec<ChromatogramEntry>> {
        Ok(Vec::new())
    }
    fn chromatogram(&mut self, _c: usize, _id: &str) -> Result<Chromatogram> {
        unreachable!()
    }
    fn method(&mut self, _c: usize) -> Result<String> {
        Ok("{}".into())
    }
}

struct MockSource {
    guscio: Vec<u8>,
    reader: HeaderOnlyReader,
}

impl ReadAt for MockSource {
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> Result<()> {
        self.guscio.read_at(offset, buf)
    }
    fn reader(&mut self) -> Option<(&mut dyn Reader, usize)> {
        Some((&mut self.reader, 0))
    }
}

#[test]
fn scaninfo_reads_reader_scan_header_without_decoding_peaks() {
    let mut reader = HeaderOnlyReader {
        samples: vec![Sample {
            id: 1,
            name: "s".into(),
            scansioni: 2,
            size: None,
        }],
        entries: vec![
            ScanEntry {
                id: "scan=1".into(),
                rt: 0.5,
                livello: 2,
                polarita: 1,
                tic: 1000.0,
                base_peak: Some(150.0),
                filtro: "FTMS + c NSI Full ms2 300.00@hcd30.00 [50.00-350.00]".into(),
                precursore: Some(300.0),
                position: None,
            },
            ScanEntry {
                id: "scan=2".into(),
                rt: 1.0,
                livello: 2,
                polarita: 1,
                tic: 2000.0,
                base_peak: Some(180.0),
                filtro: "FTMS + c NSI Full ms2 320.00@hcd30.00 [50.00-350.00]".into(),
                precursore: Some(320.0),
                position: None,
            },
        ],
    };
    let guscio = readers_mzml::guscio(&mut reader, 0).unwrap();
    // Build a minimal index with reader rows pointing at k = 0, 1.
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_spectra(2).unwrap();
    for k in 0..2 {
        w.spectrum(&Spectrum {
            index: k,
            id: format!("scan={}", k + 1),
            level: 2,
            rt: 0.5 * (k + 1) as f64,
            polarity: 1,
            filter: reader.entries[k].filtro.clone(),
            precursor: Some(300.0 + 20.0 * k as f64),
            mz: vec![150.0],
            intensity: vec![100.0],
            ..Spectrum::default()
        })
        .unwrap();
    }
    w.close_spectra().unwrap();
    let mut mzml = w.finish().unwrap();
    let len = mzml.len() as u64;
    let prep = mzlab_core::upload::prepare(&mut mzml, len, "m.mzML").unwrap();
    let idx_bytes = build_mzml_to_vec(&prep.table, &mzml, 1 << 20).unwrap().0;
    let mut idx = Index::open(idx_bytes.clone(), idx_bytes.len() as u64).unwrap();
    let mut scans = (*idx.scans).clone();
    for (k, sc) in scans.iter_mut().enumerate() {
        sc.k = Some(k);
    }
    idx.scans = std::sync::Arc::new(scans);
    let mut routes = Routes::new(idx);
    let mut src = MockSource { guscio, reader };
    let out = routes.scaninfo(1, &mut src).unwrap();
    let v = json::parse(out.as_bytes()).unwrap();
    let pairs = v.get("pairs").unwrap().arr();
    assert!(pairs.iter().any(
        |p| p.get("name").and_then(Value::str) == Some("thermo:noise")
            && p.get("value").and_then(Value::str) == Some("13.5")
    ));
    assert!(pairs.iter().any(|p| p.get("name").and_then(Value::str)
        == Some("opentfraw.reaction.activation")
        && p.get("value").and_then(Value::str) == Some("hcd")));
}
