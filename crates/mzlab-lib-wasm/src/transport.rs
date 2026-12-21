//! Rebuild a slim package in a fresh temporary OPFS file or memory sink.
use crate::{js_err, JsIo};
use js_sys::Function;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn restore_transport(
    size: u32,
    read: Function,
    write: Function,
    slim_size: u32,
    slim_sha: &str,
) -> Result<(), JsValue> {
    let source = JsIo {
        read: Some(read),
        write: None,
        len: u64::from(size),
    };
    let mut dest = JsIo {
        read: None,
        write: Some(write),
        len: 0,
    };
    mzlab_lib::transport::restore(&source, &mut dest, u64::from(slim_size), slim_sha)
        .map_err(js_err)
}
