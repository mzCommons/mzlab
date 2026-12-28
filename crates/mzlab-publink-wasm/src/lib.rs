//! wasm-bindgen bridge of `file fetch` (`mzlab_core::publink`, docs/agenti/public-link.md) for the page: the worker (`mzlab/web/public-link-worker.js`) makes the requests
//! this module names and writes the files; the reading of the link, the list and the check of each file are the command line's. A `.wasm` of its own, fetched when a link is
//! given. Errors are JSON `{"error_key", "params"}` strings, as in the engine.
#![forbid(unsafe_code)]
use mzlab_bridge::error_json;
use mzlab_core::publink::{allowed, read, Check, Look, Record};
use mzlab_core::zipread::Cut;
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
    /// The inside of the `.zip` called `name`; `len` is its size as its server tells it.
    pub fn look(&self, name: &str, len: Option<f64>) -> std::result::Result<PublicLook, JsValue> {
        Look::new(&self.0, name, len.map(|n| n as u64))
            .map(|l| PublicLook(Some(l)))
            .map_err(|e| error_json(&e))
    }
    /// The run `name` of the inside of a `.zip` as an archive of its own.
    pub fn cut(&self, name: &str) -> std::result::Result<Option<PublicCut>, JsValue> {
        let runs = self.0.pick(&[name.to_string()]);
        let run = runs.map_err(|e| error_json(&e))?.remove(0);
        Ok(self.0.cut(&run).map(PublicCut))
    }
}

/// The directory of a `.zip` while it is read (`Look`).
#[wasm_bindgen]
pub struct PublicLook(Option<Look>);

#[wasm_bindgen]
impl PublicLook {
    pub fn url(&self) -> String {
        self.0.as_ref().map_or(String::new(), |l| l.url().into())
    }
    /// The next bytes to ask, `[from, how many]`; empty when the directory is read.
    pub fn ask(&mut self) -> std::result::Result<Vec<f64>, JsValue> {
        let Some(l) = self.0.as_mut() else {
            return Ok(Vec::new());
        };
        let next = l.ask().map_err(|e| error_json(&e))?;
        Ok(next.map_or(Vec::new(), |(at, n)| vec![at as f64, n as f64]))
    }
    pub fn take(&mut self, body: Vec<u8>) -> std::result::Result<(), JsValue> {
        self.0
            .as_mut()
            .map_or(Ok(()), |l| l.take(body))
            .map_err(|e| error_json(&e))
    }
    /// The record of what is inside, once `ask` gave nothing.
    pub fn record(&mut self) -> Option<PublicRecord> {
        self.0.take().map(|l| PublicRecord(l.record()))
    }
}

/// The bytes of an archive that hold one run, and what makes them an archive (`Cut`).
#[wasm_bindgen]
pub struct PublicCut(Cut);

#[wasm_bindgen]
impl PublicCut {
    /// `[from, to, from, to...]`
    pub fn spans(&self) -> Vec<f64> {
        let all = self.0.spans.iter();
        all.flat_map(|s| [s.0 as f64, s.1 as f64]).collect()
    }
    pub fn tail(&self) -> Vec<u8> {
        self.0.tail.clone()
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
