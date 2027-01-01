//! The readers module of ONE family in the browser (the family is chosen by the Cargo feature the .wasm is built with): opens the files of a maker that the engine does not read and writes their mzML to the page piece by piece.
//! A dataset is described as in `crates/mzlab-wasm/src/natives.rs`: names (relative to the dataset), sizes, `read(i, offset, length) -> Uint8Array`.

use js_sys::Function;
use mzlab_core::readers::{FileSet, Limits, Member};
use wasm_bindgen::prelude::*;

mod dad;
mod json_text;
#[cfg(any(feature = "sciex", feature = "waters", feature = "thermo"))]
pub use dad::*;
mod convert;
pub use convert::*;
pub mod session;
use session::Sessions;

fn error_text(e: &mzlab_core::Error) -> String {
    e.to_json()
}
pub(crate) fn error_json(e: &mzlab_core::Error) -> JsValue {
    JsValue::from_str(&error_text(e))
}

/// Bytes fetched from JS at once for a small read: a reader like `opentfraw` asks for a few bytes at a time (4 for a length), and every call of `read` is a slice of a `File` read
/// synchronously (about a millisecond), so the member is read ahead in blocks.
const READ_AHEAD: usize = 256 << 10;

/// `read(i, offset, length) -> Uint8Array`: `n` bytes of member `i` at `off`.
pub(crate) fn from_js(
    read: &Function,
    i: u32,
    off: u64,
    n: usize,
) -> mzlab_core::Result<js_sys::Uint8Array> {
    let bad = || mzlab_core::Error::new("error.badIndex");
    let v = read
        .call3(
            &JsValue::NULL,
            &i.into(),
            &(off as f64).into(),
            &(n as f64).into(),
        )
        .map_err(|_| bad())?;
    let a: js_sys::Uint8Array = v.dyn_into().map_err(|_| bad())?;
    if a.length() as usize != n {
        return Err(bad());
    }
    Ok(a)
}

/// `read.into(i, offset, view)` of the page (`rust-nativo.js`, over OPFS handles): the bytes go from the handle straight into this module's memory. The view (as `lend` of
/// `crates/mzlab-wasm/src/natives.rs`, the other way) is valid during the call only: JS fills it at once, never keeps it, makes no call into the module meanwhile, and answers the bytes it put.
fn into_of(read: &Function) -> Option<Function> {
    js_sys::Reflect::get(read, &JsValue::from_str("into"))
        .ok()?
        .dyn_into()
        .ok()
}

/// `buf.len()` bytes of member `i` at `off` into `buf`: through `into` when the page has it, otherwise `read` copied.
fn read_member(
    read: &Function,
    into: Option<&Function>,
    i: u32,
    off: u64,
    buf: &mut [u8],
) -> mzlab_core::Result<()> {
    let bad = || mzlab_core::Error::new("error.badIndex");
    let Some(into) = into else {
        from_js(read, i, off, buf.len())?.copy_to(buf);
        return Ok(());
    };
    let mem: js_sys::WebAssembly::Memory = wasm_bindgen::memory().unchecked_into();
    let (at, n) = u32::try_from(buf.as_mut_ptr() as usize)
        .ok()
        .zip(u32::try_from(buf.len()).ok())
        .ok_or_else(bad)?;
    let v = js_sys::Uint8Array::new_with_byte_offset_and_length(&mem.buffer(), at, n);
    let k = into
        .call3(&JsValue::NULL, &i.into(), &(off as f64).into(), &v)
        .map_err(|_| bad())?;
    if k.as_f64() != Some(f64::from(n)) {
        return Err(bad());
    }
    Ok(())
}

/// Blocks kept by the `thermo` module: the reader alternates between the packets of the scans, the trailer records and the index, and a block thrown away by a far read is read
/// again at the next (`raw_times`: with 3 the table of a 32 MB Orbitrap file fetches 26 MB instead of 59, the 82 MB profile file 71 instead of 145). The other families keep
/// the one block they had: their gain is not measured and their `.wasm` limits leave no room for the cache.
#[cfg(feature = "thermo")]
const BLOCKS: usize = 3;

/// The longest block of a run of reads in order (the profiles of the scans, one after the other): an OPFS sync-handle read costs about 0.25 ms per call
/// plus 0.085 ms per 64 KiB, so 4 MiB blocks read the scans of a 422 MB `.raw` in about 100 calls instead of 1600 of 256 KiB.
#[cfg(feature = "thermo")]
const READ_AHEAD_MAX: usize = 4 << 20;

/// Member `i` of a dataset, read through `read` and a cache of `BLOCKS` blocks of `READ_AHEAD` bytes, growing to `READ_AHEAD_MAX` along reads in order (the small reads are served from them).
#[cfg(feature = "thermo")]
fn member_js(
    read: Function,
    i: u32,
    dim: u64,
) -> mzlab_core::blocks::BlockCache<impl FnMut(u64, &mut [u8]) -> mzlab_core::Result<()>> {
    let into = into_of(&read);
    let fetch = move |off: u64, buf: &mut [u8]| read_member(&read, into.as_ref(), i, off, buf);
    mzlab_core::blocks::BlockCache::new(fetch, dim, READ_AHEAD, BLOCKS).read_ahead(READ_AHEAD_MAX)
}

/// Member `i` of a dataset, read through `read(i, offset, length) -> Uint8Array`; the small reads are served from the last block read.
#[cfg(not(feature = "thermo"))]
struct JsMember {
    read: Function,
    into: Option<Function>,
    i: u32,
    dim: u64,
    start: u64,
    block: Vec<u8>,
}

#[cfg(not(feature = "thermo"))]
fn member_js(read: Function, i: u32, dim: u64) -> JsMember {
    JsMember {
        into: into_of(&read),
        read,
        i,
        dim,
        start: 0,
        block: Vec::new(),
    }
}

#[cfg(not(feature = "thermo"))]
impl mzlab_core::idxread::ReadAt for JsMember {
    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> mzlab_core::Result<()> {
        let end = off + buf.len() as u64;
        let inside = off >= self.start && end <= self.start + self.block.len() as u64;
        if !inside {
            let n = self.dim.saturating_sub(off).min(READ_AHEAD as u64) as usize;
            if buf.len() >= READ_AHEAD || n < buf.len() {
                // big (or past the end, for JS to refuse): as asked
                return read_member(&self.read, self.into.as_ref(), self.i, off, buf);
            }
            self.block.resize(n, 0);
            // a failed read leaves no block: its bytes may be half written
            if let Err(e) =
                read_member(&self.read, self.into.as_ref(), self.i, off, &mut self.block)
            {
                self.block.clear();
                return Err(e);
            }
            self.start = off;
        }
        let from = (off - self.start) as usize;
        buf.copy_from_slice(&self.block[from..from + buf.len()]);
        Ok(())
    }
}

/// The members of a dataset as the page describes them.
pub(crate) struct Members {
    pub(crate) names: Vec<String>,
    pub(crate) sizes: Vec<f64>,
    pub(crate) read: Function,
}

impl Members {
    fn new(names: js_sys::Array, sizes: &[f64], read: Function) -> Result<Members, JsValue> {
        let names: Vec<String> = names
            .iter()
            .map(|v| v.as_string().unwrap_or_default())
            .collect();
        if names.len() != sizes.len() || names.is_empty() {
            return Err(error_json(
                &mzlab_core::Error::new("err.file.notAccepted")
                    .with("name", names.first().cloned().unwrap_or_default()),
            ));
        }
        Ok(Members {
            names,
            sizes: sizes.to_vec(),
            read,
        })
    }

    pub(crate) fn fileset(&self) -> FileSet {
        let members = self
            .names
            .iter()
            .zip(&self.sizes)
            .enumerate()
            .map(|(i, (n, &s))| Member {
                name: n.clone(),
                dim: s as u64,
                data: Box::new(member_js(self.read.clone(), i as u32, s as u64)),
                sha1: None,
            })
            .collect();
        FileSet { members }
    }

    /// `fileset` with the SHA-1 the page already has of each member (in the order of `names`; empty or absent: the reader takes it from the bytes).
    pub(crate) fn fileset_with(&self, sha1: Option<&js_sys::Array>) -> FileSet {
        let mut fs = self.fileset();
        if let Some(known) = sha1 {
            for (x, v) in fs.members.iter_mut().zip(known.iter()) {
                x.sha1 = v.as_string().filter(|t| !t.is_empty());
            }
        }
        fs
    }
}

/// The family of this module (`agilent`, `sciex`, `thermo`, ...).
#[wasm_bindgen]
pub fn family() -> String {
    mzlab_lettori::famiglia().into()
}

/// What the module sees in a dataset: `{format, samples:[{id,name,scans}], reasons:[...]}` (a SCIEX pair is not counted: 0). The `reasons` say what the engine's reader would not give: `"srm"` (SRM only
/// as scans), `"pda"` (UV traces), `"variant"` (a file whose points the engine would misread: an Agilent `.D` QqQ MRM or Q-TOF profile or flight times, a SCIEX file of the 3200 reader). The module links no reader of the engine, so it cannot say whether the engine would have opened the file: the page knows.
#[wasm_bindgen]
pub fn probe(names: js_sys::Array, sizes: &[f64], read: Function) -> Result<String, JsValue> {
    let m = Members::new(names, sizes, read)?;
    #[cfg_attr(not(any(feature = "agilent", feature = "tutte")), allow(unused_mut))]
    let mut reasons: Vec<&str> = Vec::new();
    #[cfg(any(feature = "agilent", feature = "tutte"))]
    reasons.extend(mzlab_lettori::reasons_together(&mut m.fileset()));
    let mut l = match open_probe(m.fileset()) {
        Ok(l) => l,
        // a SCIEX file the module itself refuses (a TOF, several periods, an unknown scan type) is a variant too: the engine would read it as a 3200 and be wrong
        #[cfg(feature = "sciex")]
        Err(e)
            if matches!(
                e.key,
                "err.file.wiff"
                    | "err.file.wiffScanType"
                    | "err.file.wiffPeriods"
                    | "err.file.wiffNeeds2"
            ) =>
        {
            return Ok(r#"{"format":"sciex-wiff","samples":[],"reasons":["variant"]}"#.into())
        }
        Err(e) => return Err(error_json(&e)),
    };
    for x in mzlab_lettori::reasons(&mut *l, 0) {
        if !reasons.contains(&x) {
            reasons.push(x);
        }
    }
    let mut o = mzlab_core::json::Out::default();
    o.raw("{\"format\":")
        .str(l.format().id())
        .raw(",\"samples\":");
    json_text::samples_json(&mut o, l.samples());
    o.raw(",\"reasons\":[");
    for (i, m) in reasons.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" }).str(m);
    }
    o.raw("]}");
    Ok(o.0)
}

/// The reader of `fs` for `probe`: a SCIEX pair is judged from the block heads of sample 0 and the methods of the others (`open_probe`);
/// any other set opens as `open`.
fn open_probe(
    #[cfg_attr(not(any(feature = "sciex", feature = "tutte")), allow(unused_mut))] mut fs: FileSet,
) -> mzlab_core::Result<Box<dyn mzlab_core::readers::Reader>> {
    #[cfg(any(feature = "sciex", feature = "tutte"))]
    if mzlab_lettori::riconosci(&mut fs).is_some_and(|v| v.id == mzlab_core::wiff::reader::ENTRY.id)
    {
        return mzlab_core::wiff::reader::open_probe(fs, &Limits::sito());
    }
    mzlab_lettori::open(fs, &Limits::sito())
}

// ---- session interface (for the external reader of the engine): a reader stays open under a handle ----
thread_local! { static SESSIONS: std::cell::RefCell<Sessions> = std::cell::RefCell::new(Sessions::default()); }

pub(crate) fn with_sessions<T>(
    f: impl FnOnce(&mut Sessions) -> mzlab_core::Result<T>,
) -> Result<T, JsValue> {
    SESSIONS
        .with(|s| f(&mut s.borrow_mut()))
        .map_err(|e| error_json(&e))
}

/// Opens a dataset and keeps it under a handle (`close` frees it); `samples(h)` says what it holds.
#[wasm_bindgen]
pub fn open(names: js_sys::Array, sizes: &[f64], read: Function) -> Result<u32, JsValue> {
    let m = Members::new(names, sizes, read)?;
    open_members(m.fileset(), &m.read)
}
/// `open` with the SHA-1 of each member when the page took it while copying the file (empty text: unknown): the header of the mzML uses it instead of
/// reading the file again.
#[cfg(any(
    feature = "thermo",
    feature = "aperti",
    feature = "misc",
    feature = "traces",
    feature = "agilent",
    feature = "waters",
    feature = "bruker"
))]
#[wasm_bindgen]
pub fn open_with_sha1(
    names: js_sys::Array,
    sizes: &[f64],
    read: Function,
    sha1: js_sys::Array,
) -> Result<u32, JsValue> {
    let m = Members::new(names, sizes, read)?;
    open_members(m.fileset_with(Some(&sha1)), &m.read)
}
/// The choice of the page for the lock mass correction (`read.measured`, rust-nativo.js): the m/z as measured (`Reader::leave_lock_mass`). Only the module with such a reader.
pub(crate) fn as_measured(
    #[cfg_attr(
        not(any(feature = "misc", feature = "waters")),
        allow(unused_variables)
    )]
    l: &mut dyn mzlab_core::readers::Reader,
    #[cfg_attr(
        not(any(feature = "misc", feature = "waters")),
        allow(unused_variables)
    )]
    c: usize,
    #[cfg_attr(
        not(any(feature = "misc", feature = "waters")),
        allow(unused_variables)
    )]
    read: &Function,
) {
    #[cfg(any(feature = "misc", feature = "waters"))]
    if js_sys::Reflect::get(read, &"measured".into()).is_ok_and(|v| v.is_truthy()) {
        // a sample that cannot be read says why when it is: the choice holds for the whole reader before the answer
        let _ = l.leave_lock_mass(c);
    }
}
fn open_members(fs: FileSet, read: &Function) -> Result<u32, JsValue> {
    // as it is, without the SRM traces of `mzlab_lettori::open`: the engine reads the module through `ExternalReader` and decides itself what it does with them
    let mut l = mzlab_lettori::open_bare(fs, &Limits::sito()).map_err(|e| error_json(&e))?;
    as_measured(&mut *l, 0, read);
    with_sessions(|s| Ok(s.insert(l)))
}
#[wasm_bindgen]
pub fn samples(h: u32) -> Result<String, JsValue> {
    with_sessions(|s| s.samples(h))
}
/// The version of the binary transport of the index and the scans (`mzlab_core::transport::PROTOCOLLO`): the engine refuses a module with another.
#[wasm_bindgen]
pub fn protocol() -> u32 {
    mzlab_core::transport::PROTOCOLLO
}
/// The index of the sample as one `Uint8Array` (`mzlab_core::transport::encode_index`).
#[wasm_bindgen]
pub fn index(h: u32, c: u32) -> Result<Vec<u8>, JsValue> {
    with_sessions(|s| s.index(h, c as usize))
}
/// `index` less the TIC of the product scans (`Reader::index_rows`): no timsTOF frame is decoded for its sum before the scans are read.
#[cfg(feature = "bruker")]
#[wasm_bindgen]
pub fn index_rows(h: u32, c: u32) -> Result<Vec<u8>, JsValue> {
    with_sessions(|s| s.index_rows(h, c as usize))
}
/// The intensities of scan `k`, decoded by a helper's module: what this reader notes of them (`Reader::decoded_elsewhere`), so that it decodes none again.
#[cfg(feature = "bruker")]
#[wasm_bindgen]
pub fn decoded_elsewhere(h: u32, c: u32, k: u32, intensity: Vec<f64>) -> Result<(), JsValue> {
    with_sessions(|s| s.decoded_elsewhere(h, c as usize, k as usize, intensity))
}
/// A scan as one `Uint8Array` (`mzlab_core::transport::encode_scansione`).
#[wasm_bindgen]
pub fn scan(h: u32, c: u32, k: u32) -> Result<Vec<u8>, JsValue> {
    with_sessions(|s| s.scan(h, c as usize, k as usize))
}
/// A scan as `[head, m/z, intensities]`: the head of `transport::testa_scansione`, then views of this module's memory (`Float64Array`, and `Float32Array`
/// or, for 64-bit intensities, `Float64Array`), valid until its next call: the engine copies each in one piece instead of a block copied twice.
#[wasm_bindgen]
pub fn scan_parts(h: u32, c: u32, k: u32) -> Result<js_sys::Array, JsValue> {
    with_sessions(|s| {
        let sp = s.scan_parts(h, c as usize, k as usize)?;
        let n = sp.mz.len();
        let a = js_sys::Array::new();
        a.push(&js_sys::Uint8Array::from(
            &mzlab_core::transport::testa_scansione(sp)[..],
        ));
        // SAFETY: nothing allocates in this module between here and the engine's copy (the views are read before any other call)
        unsafe {
            a.push(&js_sys::Float64Array::view(&sp.mz));
            match &sp.wide {
                Some(w) => a.push(&js_sys::Float64Array::view(&w[..n.min(w.len())])),
                None => a.push(&js_sys::Float32Array::view(
                    &sp.intensity[..n.min(sp.intensity.len())],
                )),
            };
        }
        Ok(a)
    })
}
#[rustfmt::skip] #[wasm_bindgen] pub fn scan_extra(h: u32, c: u32, k: u32) -> Result<Vec<u8>, JsValue> { with_sessions(|s| s.scan_extra(h, c as usize, k as usize)) } // `transport::encode_extra`: the engine writes the header this reader would write
#[rustfmt::skip] #[wasm_bindgen] pub fn row_extra(h: u32, c: u32, k: u32) -> Result<Vec<u8>, JsValue> { with_sessions(|s| s.row_extra(h, c as usize, k as usize)) } // `scan_extra` less what no row of the `.mzidx` reads
/// The profile a Thermo `.raw` keeps beside its centroids (`transport::encode_scan`); undefined for a scan without one.
#[cfg(feature = "thermo")]
#[wasm_bindgen]
pub fn scan_profile(h: u32, c: u32, k: u32) -> Result<Option<Vec<u8>>, JsValue> {
    with_sessions(|s| s.scan_profile(h, c as usize, k as usize))
}
/// The points of a scan with their ion mobility, for the `mobility` module of the page (`mobility_frames`).
#[cfg(any(
    feature = "aperti",
    feature = "bruker",
    feature = "agilent",
    feature = "waters"
))]
#[wasm_bindgen]
pub fn frame(h: u32, c: u32, k: u32) -> Result<Vec<u8>, JsValue> {
    with_sessions(|s| s.frame(h, c as usize, k as usize))
}
#[wasm_bindgen]
pub fn scan_header(h: u32, c: u32, k: u32) -> Result<String, JsValue> {
    with_sessions(|s| s.scan_header(h, c as usize, k as usize))
}
#[wasm_bindgen]
pub fn chromatograms(h: u32, c: u32) -> Result<String, JsValue> {
    with_sessions(|s| s.chromatograms(h, c as usize))
}
#[wasm_bindgen]
pub fn chromatogram(h: u32, c: u32, id: &str) -> Result<String, JsValue> {
    with_sessions(|s| s.chromatogram(h, c as usize, id))
}
#[wasm_bindgen]
pub fn method(h: u32, c: u32) -> Result<String, JsValue> {
    with_sessions(|s| s.method(h, c as usize))
}
/// Leaves the profile scans out of the sample just opened (`Reader::leave_profiles`); how many.
#[cfg(feature = "shimadzu")]
#[wasm_bindgen]
pub fn leave_profiles(h: u32) -> Result<u32, JsValue> {
    with_sessions(|s| Ok(s.reader(h)?.leave_profiles() as u32))
}
/// The spectra of the sample that a truncated file declares but does not hold.
#[wasm_bindgen]
pub fn missing(h: u32, c: u32) -> Result<u32, JsValue> {
    with_sessions(|s| s.missing(h, c as usize)).map(|n| n.min(u32::MAX as usize) as u32)
}
/// The spectra the file declares, read or not (`Losses::declared`).
#[wasm_bindgen]
pub fn declared(h: u32, c: u32) -> Result<u32, JsValue> {
    with_sessions(|s| s.declared(h, c as usize)).map(|n| n.min(u32::MAX as usize) as u32)
}
/// Why the sample has scans `missing` (`Losses::cause`: `warn.file.truncated`, `warn.wiff.damaged`, `warn.raw.eventsRefused`), empty when none.
#[wasm_bindgen]
pub fn cause(h: u32, c: u32) -> Result<String, JsValue> {
    with_sessions(|s| s.cause(h, c as usize))
}
/// The `read-report/1` of the sample as JSON (what was read of what the file declares), the one `mzlab-cli file info` writes as `read_report`.
#[wasm_bindgen]
pub fn read_report(h: u32, c: u32) -> Result<String, JsValue> {
    with_sessions(|s| s.read_report(h, c as usize))
}
/// The header of the mzML of the sample as JSON (`null` when the reader has none).
#[wasm_bindgen]
pub fn file_header(h: u32, c: u32) -> Result<String, JsValue> {
    with_sessions(|s| s.file_header(h, c as usize))
}
#[rustfmt::skip] #[wasm_bindgen] pub fn table_header(h: u32, c: u32) -> Result<String, JsValue> { with_sessions(|s| s.table_header(h, c as usize)) } // what the scan table reads of it, for the index builder
#[rustfmt::skip] #[wasm_bindgen] pub fn close(h: u32) { SESSIONS.with(|s| s.borrow_mut().close(h)); }
