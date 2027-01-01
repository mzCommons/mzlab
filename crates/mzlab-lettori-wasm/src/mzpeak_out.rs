//! The mzPeak, MGF and mzML writers in the module `valida`, which has the PSI-MS table with the names of the terms: `write_mzpeak` gives the bytes of
//! `mzlab-cli file mzpeak`, `write_mgf` those of `file mgf`, `write_mzml` those of `file mzml`.
use js_sys::Function;
use mzlab_core::error::Result;
use mzlab_core::json::Out;
use wasm_bindgen::prelude::*;

/// Bytes sent to `sink` at a time: each call is an OPFS write in the page.
const BLOCK: usize = 1 << 20;

/// What is written, sent to JS in blocks: `sink(Uint8Array)`.
struct JsSink {
    sink: Function,
    held: Vec<u8>,
}

impl std::io::Write for JsSink {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.held.extend_from_slice(b);
        if self.held.len() >= BLOCK {
            self.flush()?;
        }
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        // an empty piece tells the sink of the page to empty the file and start again (rust-opfs.js)
        if self.held.is_empty() {
            return Ok(());
        }
        let sent = js_sys::Uint8Array::from(&self.held[..]);
        self.held.clear();
        let done = self.sink.call1(&JsValue::NULL, &sent);
        done.map(drop)
            .map_err(|_| std::io::Error::other("sink failed"))
    }
}

/// Calls `tell` once for each new percent.
fn percents(tell: &Function) -> impl FnMut(f64) + '_ {
    let mut told = 0;
    move |part: f64| {
        let pc = (part * 100.0) as u32;
        if pc > told {
            told = pc;
            let _ = tell.call1(&JsValue::NULL, &pc.into());
        }
    }
}

fn sink_of(sink: Function) -> JsSink {
    JsSink {
        sink,
        held: Vec::with_capacity(BLOCK + (64 << 10)),
    }
}

fn counts(bytes: u64, spectra: u64) -> String {
    let mut o = Out::default();
    o.raw("{\"bytes\":").int(bytes as i64);
    o.raw(",\"spectra\":").int(spectra as i64).raw("}");
    o.0
}

fn archive(
    name: &str,
    size: u64,
    read: &Function,
    sink: Function,
    tell: &Function,
) -> Result<String> {
    use std::io::Write;
    let mut src = crate::jsmember::member(read, 0, size);
    let mut out = sink_of(sink);
    let s =
        mzlab_lettori::mzpeak_write::write(&mut src, size, name, &mut out, &mut percents(tell))?;
    let wrote = out.flush();
    wrote.map_err(|e| mzlab_core::Error::io("err.file.mzpeakWrite", e))?;
    Ok(counts(s.bytes, s.spectra))
}

fn mgf(size: u64, read: &Function, sink: Function, tell: &Function) -> Result<String> {
    use std::io::Write;
    let mut src = crate::jsmember::member(read, 0, size);
    let mut out = sink_of(sink);
    let s = mzlab_lettori::mgf_write::write(&mut src, size, &mut out, &mut percents(tell))?;
    let wrote = out.flush();
    wrote.map_err(|e| mzlab_core::Error::io("err.file.mgfWrite", e))?;
    Ok(counts(s.bytes, s.spectra))
}

fn mzml(size: u64, read: &Function, sink: Function, tell: &Function) -> Result<String> {
    use std::io::Write;
    let mut src = crate::jsmember::member(read, 0, size);
    let mut out = sink_of(sink);
    let s = mzlab_lettori::mzml_rewrite::write(&mut src, size, &mut out, &mut percents(tell))?;
    let wrote = out.flush();
    wrote.map_err(|e| mzlab_core::Error::io("err.file.mzmlWrite", e))?;
    let mut o = Out::default();
    o.raw("{\"bytes\":").int(s.bytes as i64);
    o.raw(",\"spectra\":").int(s.spectra as i64);
    o.raw(",\"lost\":").int(s.lost as i64).raw("}");
    Ok(o.0)
}

/// The mzML `name` of `size` bytes (`read(0, offset, length) -> Uint8Array`) as an mzPeak archive, sent to `sink(Uint8Array)` in blocks; `tell` hears each percent.
/// Gives `{bytes, spectra}`. An mzML with zstd arrays needs `globalThis.mzlabZstd` (`zstd_call.rs`), otherwise the error is `error.zstdModule`.
#[wasm_bindgen]
pub fn write_mzpeak(
    name: &str,
    size: f64,
    read: Function,
    sink: Function,
    tell: Function,
) -> std::result::Result<String, JsValue> {
    archive(name, size as u64, &read, sink, &tell).map_err(|e| JsValue::from_str(&e.to_json()))
}

/// The MS/MS spectra of the mzML of `size` bytes as MGF, with the arguments of `write_mzpeak` but the name. Gives `{bytes, spectra}`.
#[wasm_bindgen]
pub fn write_mgf(
    size: f64,
    read: Function,
    sink: Function,
    tell: Function,
) -> std::result::Result<String, JsValue> {
    mgf(size as u64, &read, sink, &tell).map_err(|e| JsValue::from_str(&e.to_json()))
}

/// The mzML of `size` bytes written again (`mzml_rewrite`), with the arguments of `write_mgf`. Gives `{bytes, spectra, lost}`: `lost` spectra and chromatograms were broken.
#[wasm_bindgen]
pub fn write_mzml(
    size: f64,
    read: Function,
    sink: Function,
    tell: Function,
) -> std::result::Result<String, JsValue> {
    mzml(size as u64, &read, sink, &tell).map_err(|e| JsValue::from_str(&e.to_json()))
}
