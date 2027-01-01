//! The whole-file conversion to mzML of the readers modules (`to_mzml`, `to_mzml_with`, `last_report`).

use super::*;
use mzlab_core::readers_mzml;
use std::io::Write;

/// Bytes sent to `sink` at a time (each call is an OPFS write in the page: 1 MiB blocks cost a quarter of 64 KiB ones per byte).
const BLOCK: usize = 1 << 20;

/// Sends what is written to JS in blocks: `sink(Uint8Array)`.
struct BlockWriter {
    sink: Function,
    buf: Vec<u8>,
}

impl BlockWriter {
    fn send(&self, bytes: &[u8]) -> std::io::Result<()> {
        let a = js_sys::Uint8Array::from(bytes);
        self.sink
            .call1(&JsValue::NULL, &a)
            .map_err(|_| std::io::Error::other("sink failed"))?;
        Ok(())
    }
}

impl Write for BlockWriter {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        // A single spectrum can span many blocks. Send whole blocks directly
        // and let write_all advance through the remaining bytes.
        if self.buf.is_empty() && data.len() >= BLOCK {
            self.send(&data[..BLOCK])?;
            return Ok(BLOCK);
        }
        let n = data.len().min(BLOCK - self.buf.len());
        self.buf.extend_from_slice(&data[..n]);
        if self.buf.len() == BLOCK {
            self.flush()?;
        }
        Ok(n)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        if !self.buf.is_empty() {
            self.send(&self.buf)?;
            self.buf.clear();
        }
        Ok(())
    }
}

/// The reader of `fs` for the mzML of sample `c`: a SCIEX pair reads the heads of the blocks of that injection only (`open_solo`, as the engine does), any other set opens as `open`.
fn open_sample(
    #[cfg_attr(not(any(feature = "sciex", feature = "tutte")), allow(unused_mut))] mut fs: FileSet,
    c: usize,
) -> mzlab_core::Result<Box<dyn mzlab_core::readers::Reader>> {
    #[cfg(any(feature = "sciex", feature = "tutte"))]
    if mzlab_lettori::riconosci(&mut fs).is_some_and(|v| v.id == mzlab_core::wiff::reader::ENTRY.id)
    {
        let l = mzlab_lettori::finite::wiff_sample(fs, &Limits::sito(), c)?;
        return Ok(Box::new(mzlab_lettori::srm::SrmFromScans::new(l)));
    }
    let _ = c;
    mzlab_lettori::open(fs, &Limits::sito())
}

/// The error `key` for the page (one copy: the modules are near their size limit).
#[inline(never)]
fn coded(key: &'static str) -> JsValue {
    error_json(&mzlab_core::Error::new(key))
}

/// Sample `c` of a dataset as mzML, sent to `sink(Uint8Array)` in pieces of at most 1 MiB; `progress(done, total)` counts the spectra written. Gives the spectra the file declares beyond the ones read (`Reader::losses`).
/// Indexed mzML with no processing steps and the optical matrix when the sample has one (the page reads UV spectra and the PDA from this file only):
/// the form `mzlab-cli file convert --set conv.dad=true` writes (`flow_base.rs` `write_mzml_with`), byte for byte.
#[wasm_bindgen]
pub fn to_mzml(
    names: js_sys::Array,
    sizes: &[f64],
    read: Function,
    c: u32,
    sink: Function,
    progress: Function,
) -> Result<f64, JsValue> {
    to_mzml_with(
        names, sizes, read, c, true, "standard", "", sink, progress, None, None,
    )
}

/// `to_mzml` with the optical matrix only when `dad` and the compression of «Download .mzML» (`mzmlwrite::compression_options`): with `dad` false the file of
/// `mzlab-cli file convert` with the same `conv.numpress`, byte for byte (the download of a `.wiff` sample, also one the engine reads: the engine leaves out what `estesi` writes).
/// `dad_delay`: empty or `off` (times as acquired), `auto` or minutes, the `--dad-delay` of `file convert` (`dad_delay.rs`); a bad value is `err.conv.dadDelay`. Only `sciex` and `thermo` carry it, the others refuse it unparsed (`err.route.unavailable`) so they do not grow.
/// `centroid` (only `sciex`, the others refuse it so they do not grow): the profile scans as one point per peak, the file of the step `spectra.centroid` of `mzlab-cli flow run`.
/// `sha1`: the SHA-1 of each member of the user's files, in the order of `names` (empty text: taken from the bytes of `read`). The page gives it when `read` serves a
/// copy that holds only the byte ranges of one sample (zeros elsewhere), whose checksum is not the one of the source file.
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn to_mzml_with(
    names: js_sys::Array,
    sizes: &[f64],
    read: Function,
    c: u32,
    dad: bool,
    compression: &str,
    dad_delay: &str,
    sink: Function,
    progress: Function,
    centroid: Option<bool>,
    sha1: Option<js_sys::Array>,
) -> Result<f64, JsValue> {
    let opz = mzlab_core::mzmlwrite::compression_options(compression)
        .ok_or_else(|| coded("err.file.mzmlWrite"))?;
    let dad_delay = match dad_delay {
        "" => mzlab_core::dad_delay::DadDelay::Off,
        #[cfg(any(feature = "sciex", feature = "thermo"))]
        v => mzlab_core::dad_delay::parse_param(v).map_err(|e| error_json(&e))?,
        #[cfg(not(any(feature = "sciex", feature = "thermo")))]
        _ => return Err(coded("err.route.unavailable")),
    };
    let m = Members::new(names, sizes, read)?;
    let fs = m.fileset_with(sha1.as_ref());
    let mut l = open_sample(fs, c as usize).map_err(|e| error_json(&e))?;
    super::as_measured(&mut *l, c as usize, &m.read);
    if centroid == Some(true) {
        #[cfg(feature = "sciex")]
        {
            l = mzlab_core::readers_centroids::centroidato(l);
        }
        #[cfg(not(feature = "sciex"))]
        return Err(error_json(&mzlab_core::Error::new("err.route.unavailable")));
    }
    let mut open = |again: bool| {
        let out = BlockWriter {
            sink: sink.clone(),
            buf: Vec::new(),
        };
        // an empty block: the page empties what it kept, the file comes again from its start (`write_whole`)
        if again {
            out.send(&[])
                .map_err(|_| mzlab_core::Error::new("err.file.mzmlWrite"))?;
        }
        Ok(out)
    };
    let mut tell = |done: usize, total: usize| {
        let _ = progress.call2(
            &JsValue::NULL,
            &(done as f64).into(),
            &(total as f64).into(),
        );
    };
    let conv = readers_mzml::Conversion {
        steps: Some(&[]),
        opz: mzlab_core::mzmlwrite::Options {
            dad,
            dad_delay,
            ..opz
        },
        ..readers_mzml::Conversion::default()
    };
    let (mut out, _) = conv
        .write_whole(&mut *l, c as usize, &mut open, &mut tell)
        .map_err(|e| error_json(&e))?;
    out.flush().map_err(|_| coded("err.file.mzmlWrite"))?;
    // asked once the scans are read: the ones whose data did not decode are counted then
    let losses = l.losses(c as usize).map_err(|e| error_json(&e))?;
    let lacking = losses.shown();
    // the account of this read for the page, asked with `last_report` right after (the same document as `read_report` of a session)
    let text = mzlab_core::readers::report::of_reader(&mut *l, c as usize, &losses);
    LAST_REPORT.with(|r| *r.borrow_mut() = text);
    Ok(lacking as f64)
}

thread_local! { static LAST_REPORT: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) }; }

/// The `read-report/1` of the last `to_mzml` / `to_mzml_with` of this module (empty before the first one).
#[wasm_bindgen]
pub fn last_report() -> String {
    LAST_REPORT.with(|r| r.borrow().clone())
}
