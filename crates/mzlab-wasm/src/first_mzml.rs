//! An mzML before its index: one scan, or a product of it, read straight from the file with its prepared table (`mzlab_core::early_scan::mzml`).

use js_sys::Function;
use mzlab_core::early_scan::mzml::Table;
use wasm_bindgen::prelude::*;

/// The scan table of `prepare_upload` kept to answer the scans the page asks while the index is built.
#[wasm_bindgen]
pub struct EarlyMzml(Table);

#[wasm_bindgen]
impl EarlyMzml {
    /// `rows`: the `scans_json` of a file of `size` bytes; nothing when the table is too long or damaged.
    pub fn open(size: f64, rows: &[u8]) -> Option<EarlyMzml> {
        Table::new(size as u64, rows).map(EarlyMzml)
    }

    /// Survey `k` (negative: the one nearest to `rt`) as `early_scan/1`; empty when only the index can give it.
    pub fn scan(&self, read: Function, k: i32, rt: f64) -> Vec<u8> {
        let k = usize::try_from(k).ok().or_else(|| self.0.nearest(rt));
        k.and_then(|k| self.0.scan(&mut crate::JsReader { read }, k))
            .unwrap_or_default()
    }

    /// The first MS2 of survey `parent` (`k` negative), or its MS2 `k`; empty when the table ties none to it.
    pub fn child(&self, read: Function, parent: u32, k: i32) -> Vec<u8> {
        self.0
            .child(
                &mut crate::JsReader { read },
                parent as usize,
                usize::try_from(k).ok(),
            )
            .unwrap_or_default()
    }
}
