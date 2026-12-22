//! wasm-bindgen bridge of the user's correction of a Waters function (`mzlab_core::functions`, `docs/agenti/functions.md`): the functions of an index and how each
//! is read, and the writing of a correction in it, as `mzlab-cli --function` and the app do. A `.wasm` of its own because the need is rare; fetched by
//! `mzlab/web/rust-functions.js` on the first request. Errors are JSON `{"error_key", "params"}` strings, as in the engine.
#![forbid(unsafe_code)]
use js_sys::{Function, Uint8Array};
use mzlab_core::functions;
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_core::mzidx::Output;
use wasm_bindgen::prelude::*;

/// Stable version of the bridge: the page checks that the loaded `.wasm` is the one it was built with.
const BRIDGE: &str = "functions/1";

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
