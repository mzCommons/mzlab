//! Streaming library importer bridge (`Importer`) for the worker: parses MSP/MGF/MassBank/JSON into an `.mzlib` archive.
use crate::{io_err, js_err, JsIo};
use js_sys::Function;
use mzlab_lib::build::{BuildOpts, Builder};
use mzlab_lib::error::{Error, Result};
use mzlab_lib::parse::{detect, Parser};
use mzlab_lib::spec::{Spectrum, MAX_RAW_PEAKS};
use serde_json::json;
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::prelude::*;

/// The scratch file of the builder must report its length at the start (0: it is empty).
pub(crate) fn scratch(read: Function, write: Function) -> JsIo {
    JsIo {
        read: Some(read),
        write: Some(write),
        len: u64::MAX / 4,
    }
}

type SpectrumSink = Box<dyn FnMut(Spectrum)>;

#[wasm_bindgen]
pub struct Importer {
    parser: Option<Parser<SpectrumSink>>,
    builder: Rc<RefCell<Option<Builder<JsIo>>>>,
    queue: Rc<RefCell<Vec<Spectrum>>>,
    failed: Option<Error>,
}

#[wasm_bindgen]
impl Importer {
    /// `scratch_read(offset, length)` / `scratch_write(offset, bytes)`: a temporary file or memory kept by the worker.
    #[wasm_bindgen(constructor)]
    pub fn new(
        name: &str,
        head: &[u8],
        scratch_read: Function,
        scratch_write: Function,
    ) -> std::result::Result<Importer, JsValue> {
        let fmt = detect(name, head).map_err(js_err)?;
        let queue: Rc<RefCell<Vec<Spectrum>>> = Rc::new(RefCell::new(Vec::new()));
        let q2 = queue.clone();
        let parser: Parser<Box<dyn FnMut(Spectrum)>> =
            Parser::new(fmt, Box::new(move |s| q2.borrow_mut().push(s)));
        let mut sc = scratch(scratch_read, scratch_write);
        sc.len = 0;
        let builder = Builder::new(sc, BuildOpts::default());
        Ok(Importer {
            parser: Some(parser),
            builder: Rc::new(RefCell::new(Some(builder))),
            queue,
            failed: None,
        })
    }

    /// An importer with no file to parse: spectra are given one by one with `add_spectrum` (the conversion of the old `MZL1` archives).
    #[wasm_bindgen(js_name = forSpectra)]
    pub fn for_spectra(scratch_read: Function, scratch_write: Function) -> Importer {
        let mut sc = scratch(scratch_read, scratch_write);
        sc.len = 0;
        Importer {
            parser: None,
            builder: Rc::new(RefCell::new(Some(Builder::new(sc, BuildOpts::default())))),
            queue: Rc::new(RefCell::new(Vec::new())),
            failed: None,
        }
    }

    /// One spectrum; `fields` is a JSON array of up to ten texts (name, adduct, collision energy, instrument, formula, InChIKey, SMILES, accession, authors, licence).
    #[wasm_bindgen(js_name = addSpectrum)]
    pub fn add_spectrum(
        &mut self,
        prec: f64,
        pol: i32,
        mz: &[f64],
        it: &[f64],
        fields: &str,
    ) -> std::result::Result<(), JsValue> {
        let f: Vec<String> = serde_json::from_str(fields).unwrap_or_default();
        let g = |i: usize| f.get(i).cloned().unwrap_or_default();
        let meta = mzlab_lib::spec::Meta::from_fields([
            g(0),
            g(1),
            g(2),
            g(3),
            g(4),
            g(5),
            g(6),
            g(7),
            g(8),
            g(9),
        ]);
        self.queue.borrow_mut().push(Spectrum {
            prec,
            pol: pol as i8,
            mz: mz.to_vec(),
            it: it.to_vec(),
            meta,
            rt: None,
            ri: None,
            ei: false,
            isolation: None,
        });
        self.drain().map_err(js_err)
    }

    /// Where the library comes from (the file name, a version when the source states one, the SHA-256 of the file); written to the library info at `finish`.
    #[wasm_bindgen(js_name = setSource)]
    pub fn set_source(&mut self, source: &str, version: &str, sha256: &str) {
        if let Some(b) = self.builder.borrow_mut().as_mut() {
            b.set_source(source, version, sha256);
        }
    }

    /// The chromatography of the retention times, as the author names it; written to the library info at `finish`.
    #[wasm_bindgen(js_name = setChrom)]
    pub fn set_chrom(&mut self, chrom: &str) -> std::result::Result<(), JsValue> {
        let mut g = self.builder.borrow_mut();
        g.as_mut()
            .map_or(Ok(()), |b| b.set_chrom(chrom).map_err(js_err))
    }

    /// Feeds bytes to the optional file-wide comma pre-scan before `push`.
    #[wasm_bindgen(js_name = scanChunk)]
    pub fn scan_chunk(&mut self, chunk: &[u8]) {
        if let Some(p) = self.parser.as_mut() {
            p.scan_chunk(chunk);
        }
    }

    /// Locks file-wide comma interpretation from `scanChunk` calls before `push`.
    #[wasm_bindgen(js_name = finishScan)]
    pub fn finish_scan(&mut self) {
        if let Some(p) = self.parser.as_mut() {
            p.finish_scan();
        }
    }

    /// Feeds the next bytes of the file.
    pub fn push(&mut self, chunk: &[u8]) -> std::result::Result<(), JsValue> {
        if let Some(p) = self.parser.as_mut() {
            p.push(chunk);
        }
        self.drain().map_err(js_err)
    }

    fn drain(&mut self) -> Result<()> {
        if let Some(e) = &self.failed {
            return Err(e.clone());
        }
        let items: Vec<Spectrum> = std::mem::take(&mut *self.queue.borrow_mut());
        let mut b = self.builder.borrow_mut();
        let b = b.as_mut().ok_or_else(io_err)?;
        for s in items {
            if let Err(e) = b.add(&s) {
                self.failed = Some(e.clone());
                return Err(e);
            }
        }
        Ok(())
    }

    /// Spectra kept so far.
    pub fn count(&self) -> u32 {
        self.builder.borrow().as_ref().map_or(0, |b| b.len() as u32)
    }

    /// Ends the file and writes the library through `out_write(offset, bytes)`; the answer is a JSON summary.
    pub fn finish(&mut self, out_write: Function) -> std::result::Result<String, JsValue> {
        if let Some(p) = self.parser.as_mut() {
            p.end();
        }
        self.drain().map_err(js_err)?;
        let (stats, comma_first) = self
            .parser
            .as_ref()
            .map(|p| (p.stats, p.first_comma_ambig().unwrap_or("")))
            .unwrap_or_default();
        let b = self
            .builder
            .borrow_mut()
            .take()
            .ok_or_else(|| js_err(io_err()))?;
        let mut out = JsIo {
            read: None,
            write: Some(out_write),
            len: 0,
        };
        let info = b.finish(&mut out).map_err(|e| {
            if e.key == "lib.err.noSpectrum" {
                Error::new("lib.err.noSpectrum").with("dropped", stats.dropped + stats.read)
            } else {
                e
            }
        });
        let info = info.map_err(js_err)?;
        Ok(json!({
            "n": info.n_spectra, "peaks": info.n_peaks, "bytes": info.bytes, "pos": info.pos, "neg": info.neg,
            "read": stats.read, "dropped": stats.dropped + info.emptied, "noPrec": stats.no_prec, "noPeaks": stats.no_peaks + info.emptied, "broken": stats.broken, "cut": stats.cut, "cutAt": MAX_RAW_PEAKS,
            "commaAmbig": stats.comma_ambig, "commaMixed": stats.comma_mixed, "commaFirst": comma_first,
            "countMismatch": stats.count_mismatch, "halfPeak": stats.half_peak, "chargeConflict": stats.charge_conflict,
        })
        .to_string())
    }
}
