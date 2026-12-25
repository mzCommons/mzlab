//! wasm-bindgen bridge of `file unzip` (`mzlab_core::zipread`, docs/agenti/zip-open.md). The page gives callbacks that read the `.zip` and write the files into
//! OPFS; the document is `unzip-run/1`, byte for byte the command line's. A `.wasm` of its own, fetched when a `.zip` is dropped (`mzlab/web/rust-zip.js`).
//! Errors are JSON `{"error_key", "params"}` strings, as in the engine.
#![forbid(unsafe_code)]
use js_sys::{Function, Reflect, Uint8Array};
use mzlab_core::pack_read::FileSink;
use mzlab_core::{zipread, Error, Result};
use wasm_bindgen::prelude::*;

/// Stable version of the bridge: the page checks that the loaded `.wasm` is the one it was built with.
const BRIDGE: &str = "zip/1";

#[wasm_bindgen]
pub fn version() -> String {
    BRIDGE.to_string()
}

/// The message of a panic goes to a global of the worker (`__mzlabPanic`) before the abort, as in the engine.
#[wasm_bindgen(start)]
pub fn start() {
    std::panic::set_hook(Box::new(|info| {
        let _ = Reflect::set(
            &js_sys::global(),
            &"__mzlabPanic".into(),
            &info.to_string().into(),
        );
    }));
}

fn what(v: &JsValue) -> String {
    v.as_string()
        .or_else(|| {
            Reflect::get(v, &"message".into())
                .ok()
                .and_then(|m| m.as_string())
        })
        .unwrap_or_else(|| "callback failed".into())
}

/// The `.zip` read through `read(offset, length)`.
struct JsZip(Function);

impl mzlab_core::idxread::ReadAt for JsZip {
    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> Result<()> {
        let input = |d: String| Error::new("err.run.input").with("detail", d);
        let v = self
            .0
            .call2(
                &JsValue::NULL,
                &(off as f64).into(),
                &(buf.len() as f64).into(),
            )
            .map_err(|e| input(what(&e)))?;
        let a: Uint8Array = v
            .dyn_into()
            .map_err(|_| input("read did not give a Uint8Array".into()))?;
        if a.length() as usize != buf.len() {
            return Err(input(
                "the archive is shorter than its directory says".into(),
            ));
        }
        a.copy_to(buf);
        Ok(())
    }
}

/// `{exists(path) -> bool, begin(path), write(bytes), end(keep)}`: the page's way of writing the files.
struct JsFiles(JsValue);

impl JsFiles {
    fn call(&self, name: &str, args: &[JsValue]) -> Result<JsValue> {
        let out = |d: String| Error::new("err.run.output").with("detail", d);
        let f: Function = Reflect::get(&self.0, &name.into())
            .map_err(|e| out(what(&e)))?
            .dyn_into()
            .map_err(|_| out(format!("no {name} callback")))?;
        let a = js_sys::Array::new();
        for x in args {
            a.push(x);
        }
        f.apply(&self.0, &a).map_err(|e| out(what(&e)))
    }
}

impl FileSink for JsFiles {
    fn exists(&mut self, path: &str) -> Result<bool> {
        Ok(self.call("exists", &[path.into()])?.is_truthy())
    }
    fn begin(&mut self, path: &str) -> Result<()> {
        self.call("begin", &[path.into()]).map(|_| ())
    }
    fn write(&mut self, bytes: &[u8]) -> Result<()> {
        self.call("write", &[Uint8Array::from(bytes).into()])
            .map(|_| ())
    }
    fn end(&mut self, keep: bool) -> Result<()> {
        self.call("end", &[keep.into()]).map(|_| ())
    }
}

/// `unzip-run/1` (`file unzip`): the mass-spectrometry files of a `.zip` of `len` bytes named `archive` are written through `files` (`{exists, begin, write, end}`);
/// `max_bytes` caps what they inflate to; without `force` an existing file is `err.pack.exists`; `dry_run` writes nothing.
#[wasm_bindgen]
pub fn unzip(
    len: f64,
    archive: &str,
    read: Function,
    files: JsValue,
    max_bytes: f64,
    force: bool,
    dry_run: bool,
) -> std::result::Result<String, JsValue> {
    let (e, p) = zipread::unzip(
        &mut JsZip(read),
        len as u64,
        archive,
        &mut JsFiles(files),
        zipread::Limit::Usual(max_bytes as u64),
        force,
        dry_run,
    )
    .map_err(|e| JsValue::from_str(&e.to_json()))?;
    Ok(zipread::run_json(&e, &p, dry_run))
}
