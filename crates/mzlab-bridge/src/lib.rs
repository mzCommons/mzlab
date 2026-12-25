//! What the small wasm-bindgen bridges of the site share: `bridge!` (the version the page checks and the panic hook), the JSON text of an error
//! and the readers of the bytes that JavaScript holds. A plain library, linked into each `.wasm`: it exports nothing by itself.
#![forbid(unsafe_code)]
use js_sys::{Function, Uint8Array};
use mzlab_core::idxread::{read_error, ReadAt};
use mzlab_core::{Error, Result};
use wasm_bindgen::{JsCast, JsValue};

/// Exports `version()`, which the page compares with the one it was built with, and `start()`, which installs the panic hook.
/// The crate that calls it needs `wasm-bindgen` among its dependencies.
#[macro_export]
macro_rules! bridge {
    ($version:literal) => {
        #[wasm_bindgen::prelude::wasm_bindgen]
        pub fn version() -> String {
            $version.to_string()
        }

        #[wasm_bindgen::prelude::wasm_bindgen(start)]
        pub fn start() {
            $crate::keep_panic();
        }
    };
}

/// The message of a panic goes to a global of the worker (`__mzlabPanic`) before the abort, as in the engine, so the supervisor can keep it.
pub fn keep_panic() {
    std::panic::set_hook(Box::new(|info| {
        let _ = js_sys::Reflect::set(
            &js_sys::global(),
            &"__mzlabPanic".into(),
            &info.to_string().into(),
        );
    }));
}

/// `{"error_key", "params"}`, the errors of the engine as the page reads them.
pub fn error_json(e: &Error) -> JsValue {
    JsValue::from_str(&e.to_json())
}

/// The text of what a JavaScript callback threw.
pub fn thrown(v: &JsValue) -> String {
    v.as_string()
        .or_else(|| {
            js_sys::Reflect::get(v, &"message".into())
                .ok()
                .and_then(|m| m.as_string())
        })
        .unwrap_or_else(|| "callback failed".into())
}

/// Copies the answer of a JavaScript reader into `buf`: `no_bytes` when it threw or gave no `Uint8Array`, `short` when the length is another.
pub fn fill(
    answer: std::result::Result<JsValue, JsValue>,
    buf: &mut [u8],
    no_bytes: impl Fn() -> Error,
    short: impl FnOnce() -> Error,
) -> Result<()> {
    let v = answer.map_err(|_| no_bytes())?;
    let a: Uint8Array = v.dyn_into().map_err(|_| no_bytes())?;
    if a.length() as usize != buf.len() {
        return Err(short());
    }
    a.copy_to(buf);
    Ok(())
}

/// Bytes of one file asked to JavaScript: `read(offset, length) -> Uint8Array`.
pub struct JsReader(pub Function);

impl ReadAt for JsReader {
    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> Result<()> {
        let len = buf.len();
        let bad = || read_error(off, len);
        let answer = self
            .0
            .call2(&JsValue::NULL, &(off as f64).into(), &(len as f64).into());
        fill(answer, buf, bad, bad)
    }
}

/// Bytes of file `k` of a series asked to JavaScript: `read(k, offset, length) -> Uint8Array`.
pub struct JsSeriesReader {
    pub read: Function,
    pub k: u32,
}

impl ReadAt for JsSeriesReader {
    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> Result<()> {
        let answer = self.read.call3(
            &JsValue::NULL,
            &self.k.into(),
            &(off as f64).into(),
            &(buf.len() as f64).into(),
        );
        fill(
            answer,
            buf,
            || Error::new("error.io"),
            || Error::new("error.badIndex"),
        )
    }
}
