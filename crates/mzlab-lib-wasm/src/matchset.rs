//! `MatchSet`: the libraries a search runs over, opened together; see `mzlab_lib::libmatch_req`.
mod completa;
mod flowset;
use super::{js_err, JsIo};
use js_sys::Function;
use mzlab_lib::error::Error;
use mzlab_lib::libset::LibSet;
use mzlab_lib::read::Library;
use wasm_bindgen::prelude::*;

/// The libraries a search runs over, opened together (`mzlab_lib::libset`): one request text in, one `libmatch/1` document out
/// (`mzlab_lib::libmatch_req::match_text`, the function `mzlab-cli spectrum match` and the app's `libmatch` op call). The tab of the information bar only draws it.
#[wasm_bindgen]
pub struct MatchSet {
    inner: LibSet<JsIo>,
}

#[wasm_bindgen]
impl MatchSet {
    /// `readers[k](offset, length)` reads library k of `sizes[k]` bytes; `cache_bytes` is the cache share of each library.
    pub fn open(
        readers: Vec<Function>,
        sizes: &[f64],
        cache_bytes: f64,
    ) -> std::result::Result<MatchSet, JsValue> {
        if readers.len() != sizes.len() {
            return Err(js_err(
                Error::new("err.lib.match.request").with("field", "sizes"),
            ));
        }
        let mut libs = Vec::with_capacity(readers.len());
        for (read, size) in readers.into_iter().zip(sizes) {
            let src = JsIo {
                read: Some(read),
                write: None,
                len: *size as u64,
            };
            libs.push(Library::open(src, cache_bytes as usize).map_err(js_err)?);
        }
        Ok(MatchSet {
            inner: LibSet::new(libs).map_err(js_err)?,
        })
    }

    /// The `libmatch/1` text of a request (see `mzlab_lib::libmatch_req`); errors as `{"error_key", "params"}`.
    #[wasm_bindgen(js_name = matchText)]
    pub fn match_text(&self, request: &str) -> std::result::Result<String, JsValue> {
        mzlab_lib::libmatch_req::match_text(&self.inner, request).map_err(js_err)
    }
}
