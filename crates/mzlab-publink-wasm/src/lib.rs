//! wasm-bindgen bridge of `file fetch` (`mzlab_core::publink`, docs/agenti/public-link.md) for the page: the worker (`mzlab/web/public-link-worker.js`) makes the requests
//! this module names and writes the files; the reading of the link, the list and the check of each file are the command line's. A `.wasm` of its own, fetched when a link is
//! given. Errors are JSON `{"error_key", "params"}` strings, as in the engine.
#![forbid(unsafe_code)]
use mzlab_bridge::error_json;
use mzlab_core::publink::{allowed, read, Check, Record};
use wasm_bindgen::prelude::*;

mzlab_bridge::bridge!("publink/1");

#[wasm_bindgen]
pub struct PublicRecord(Record);

#[wasm_bindgen]
impl PublicRecord {
    #[wasm_bindgen(constructor)]
    pub fn new(link: &str) -> std::result::Result<PublicRecord, JsValue> {
        read(link)
            .and_then(Record::in_browser)
            .map(PublicRecord)
            .map_err(|e| error_json(&e))
    }
    /// The next address of the list, `undefined` when it is complete.
    pub fn ask(&self) -> Option<String> {
        self.0.ask()
    }
    pub fn take(&mut self, body: &[u8]) -> std::result::Result<(), JsValue> {
        self.0.take(body).map_err(|e| error_json(&e))
    }
    /// `public-files/1` of the whole record.
    pub fn json(&self) -> String {
        self.0.json(&self.0.runs(), false)
    }
    /// The check of the file at `url` of the list.
    pub fn check(&self, url: &str) -> Option<PublicCheck> {
        self.0.check(url).map(|c| PublicCheck(Some(c)))
    }
}

/// Is this one of the addresses a list or a file may come from? The page asks it of the address a redirect ended at.
#[wasm_bindgen]
pub fn public_host(url: &str) -> bool {
    allowed(url)
}

#[wasm_bindgen]
pub struct PublicCheck(Option<Check>);

#[wasm_bindgen]
impl PublicCheck {
    pub fn add(&mut self, bytes: &[u8]) -> std::result::Result<(), JsValue> {
        self.0
            .as_mut()
            .map_or(Ok(()), |c| c.add(bytes))
            .map_err(|e| error_json(&e))
    }
    pub fn end(&mut self) -> std::result::Result<(), JsValue> {
        self.0
            .take()
            .map_or(Ok(()), Check::end)
            .map_err(|e| error_json(&e))
    }
}
