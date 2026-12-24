//! wasm-bindgen bridge of the routes on the method of a file and on how it is read: `file method` (`file_method`), the ion-scale values of a method (`ion_facts`), the Agilent method
//! folders `*.m` outside any run (`agilent_m_*`), the methods loaded in the session with the gradients (`labs.rs`), the user's correction of a Waters function (`functions_*`, docs/agenti/functions.md) and the detection parameters measured on
//! several files (`estimate_set`). One `.wasm` for all of them because they share most of their code and are short (docs/agenti/wasm-join.md); fetched on the first of these
//! requests (`rust-filemethod.js`, `rust-metodo.js`, `rust-worker-lab.js`, `rust-functions.js`, `rust-worker.js`). Errors are JSON `{"error_key", "params"}` strings, as in the engine.
#![forbid(unsafe_code)]
use js_sys::{Function, Uint8Array};
use mzlab_core::functions;
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_core::mzidx::Output;
use wasm_bindgen::prelude::*;

mod labs;

/// Stable version of the bridge: the page checks that the loaded `.wasm` is the one it was built with.
const BRIDGE: &str = "filemethod/3";

fn error_json(e: &mzlab_core::Error) -> JsValue {
    JsValue::from_str(&e.to_json())
}

#[wasm_bindgen]
pub fn version() -> String {
    BRIDGE.to_string()
}

/// The message of a panic goes to a global of the worker (`__mzlabPanic`) before the abort, as in the engine.
#[wasm_bindgen(start)]
pub fn start() {
    std::panic::set_hook(Box::new(|info| {
        let _ = js_sys::Reflect::set(
            &js_sys::global(),
            &"__mzlabPanic".into(),
            &info.to_string().into(),
        );
    }));
}

/// `file_method/1` of sample `sample` (negative: an mzML, no sample id) the bytes `mzlab-cli file method` prints;
/// `method` is the `method/1` text, empty when the file carries none.
#[wasm_bindgen]
pub fn file_method(sample: i32, method: &str, items: &str) -> Result<String, JsValue> {
    let id = u32::try_from(sample).ok();
    let m = (!method.is_empty()).then_some(method);
    mzlab_core::filemethod::document(id, m, items).map_err(|e| error_json(&e))
}

/// The ion-scale method values of `method` (the `method/1` text, empty when the file carries none) for `scan_type` (`""`: every kind): the
/// `{"query","read"}` document of `mzlab_core::ionfacts::read_json`, whose `query` the page appends to `api/rawxic` (`ions=1`).
#[wasm_bindgen]
pub fn ion_facts(method: &str, scan_type: &str) -> Result<String, JsValue> {
    mzlab_core::ionfacts::read_json(method, scan_type).map_err(|e| error_json(&e))
}

/// `method/1` of the folder `name`: `names` = the paths inside the folder, one per line, `lens` = the length of each file, `data` = the bytes of all of them one after the other.
#[wasm_bindgen]
pub fn agilent_m_metodo(name: &str, names: &str, lens: &[u32], data: &[u8]) -> String {
    let mut files = Vec::new();
    let mut at = 0usize;
    for (n, len) in names.split('\n').zip(lens) {
        let end = (at + *len as usize).min(data.len());
        files.push((n, &data[at..end]));
        at = end;
    }
    mzlab_core::agilent::quant::metodo_m(name, &files)
}

/// The rows of the check table for the folder `name` (its `method/1` from `agilent_m_metodo`) against the `method/1` of the open run:
/// `[{what, method, data, status}]`, as `mzlab-cli method check` writes them.
#[wasm_bindgen]
pub fn agilent_m_check(name: &str, m_doc: &str, run_doc: &str) -> Result<String, JsValue> {
    mzlab_core::agilent::quant::check::check_json(name, m_doc, run_doc).map_err(|e| error_json(&e))
}

/// The detection parameters measured on several files put together, `estimate/1` (`mzlab_core::estimates::route`): `{"files": [...], "plan": ...}` in, JSON out.
#[wasm_bindgen]
pub fn estimate_set(body: &str) -> Result<String, JsValue> {
    mzlab_core::estimates::route(body).map_err(|e| error_json(&e))
}

/// An index file held by JS: `read(offset, length) -> Uint8Array` and `write(offset, Uint8Array)`, which throws when not every byte was kept.
struct JsFile {
    read: Function,
    write: Option<Function>,
}

impl ReadAt for JsFile {
    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> mzlab_core::Result<()> {
        let bad = || mzlab_core::idxread::read_error(off, buf.len());
        let (at, len) = ((off as f64).into(), (buf.len() as f64).into());
        let v = self
            .read
            .call2(&JsValue::NULL, &at, &len)
            .map_err(|_| bad())?;
        let a: Uint8Array = v.dyn_into().map_err(|_| bad())?;
        if a.length() as usize != buf.len() {
            return Err(bad());
        }
        a.copy_to(buf);
        Ok(())
    }
}

impl Output for JsFile {
    fn write_at(&mut self, offset: u64, data: &[u8]) -> mzlab_core::Result<()> {
        let bad = || mzlab_core::Error::new("err.file.index").with("detail", "write");
        let write = self.write.as_ref().ok_or_else(bad)?;
        write
            .call2(
                &JsValue::NULL,
                &(offset as f64).into(),
                &Uint8Array::from(data),
            )
            .map(|_| ())
            .map_err(|_| bad())
    }
}

/// The `functions/1` text of the index of `size` bytes: each function that can be corrected, its automatic reading and the one in use.
#[wasm_bindgen]
pub fn functions_list(size: f64, read: Function) -> Result<String, JsValue> {
    let file = JsFile { read, write: None };
    let ix = Index::open(file, size as u64).map_err(|e| error_json(&e))?;
    Ok(functions::list_json(&functions::list(&ix.scans, &ix.run)))
}

/// Makes `text` (`2=ms2`, empty: the automatic reading) the corrections of the index of the file `name` and gives its new size: the caller cuts the file there.
#[wasm_bindgen]
pub fn functions_apply(
    size: f64,
    read: Function,
    write: Function,
    name: &str,
    text: &str,
) -> Result<f64, JsValue> {
    let mut file = JsFile {
        read,
        write: Some(write),
    };
    functions::parse(text)
        .and_then(|list| {
            functions::apply(&mut file, size as u64, &functions::for_file(&list, name))
        })
        .map(|n| n as f64)
        .map_err(|e| error_json(&e))
}
