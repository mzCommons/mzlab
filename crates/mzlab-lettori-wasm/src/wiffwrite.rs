//! The module `wiffwrite` of the page: the read-only `.wiff` inventory and verify of `mzlab-cli file inventory|verify` (`mzlab_core::wiff::inventory`), reading the pairs through the
//! page's `read(member, offset, length) -> Uint8Array` callback (the pairs lie one after the other: member 2k is the `.wiff`, 2k+1 its `.wiff.scan`). It returns the
//! JSON text the command prints, byte for byte. A module of its own so that the readers modules and the engine do not carry it.
use js_sys::Function;
use mzlab_core::readers::{FileSet, Limits, Member};
use wasm_bindgen::prelude::*;

/// The pairs `names` / `sizes` (two members each) as file sets.
fn sets(names: &[String], sizes: &[f64], read: &Function) -> Vec<FileSet> {
    names
        .chunks(2)
        .zip(sizes.chunks(2))
        .enumerate()
        .map(|(k, (n, d))| FileSet {
            members: n
                .iter()
                .zip(d)
                .enumerate()
                .map(|(j, (name, dim))| Member {
                    name: name.clone(),
                    dim: *dim as u64,
                    data: Box::new(crate::jsmember::member(
                        read,
                        (2 * k + j) as u32,
                        *dim as u64,
                    )),
                    sha1: None,
                })
                .collect(),
        })
        .collect()
}

fn err(e: mzlab_core::Error) -> JsValue {
    JsValue::from_str(&format!("{{\"error_key\":\"{}\",\"params\":{{}}}}", e.key))
}

/// The name of this module (as `family()` of the readers modules).
#[wasm_bindgen]
pub fn family() -> String {
    "wiffwrite".into()
}

/// `wiff.list/1` of the pairs whose members are `names` and `sizes` (`.wiff`, `.wiff.scan`, ...): the text `mzlab-cli file inventory` prints. `full` is `--full`.
#[wasm_bindgen]
pub fn wiff_list(
    names: Vec<String>,
    sizes: Vec<f64>,
    full: bool,
    read: Function,
) -> Result<String, JsValue> {
    mzlab_core::wiff::inventory::list(sets(&names, &sizes, &read), &Limits::sito(), full)
        .map(|r| r.0 + "\n")
        .map_err(err)
}

/// `wiff.verify/1`: the first pair against the others (the sources): the text `mzlab-cli file verify` prints.
#[wasm_bindgen]
pub fn wiff_verify(names: Vec<String>, sizes: Vec<f64>, read: Function) -> Result<String, JsValue> {
    let mut all = sets(&names, &sizes, &read);
    if all.len() < 2 {
        return Err(err(mzlab_core::Error::new("err.file.wiffNoSource")));
    }
    let out = all.remove(0);
    mzlab_core::wiff::inventory::verify(out, all, &Limits::sito())
        .map(|r| r.0 + "\n")
        .map_err(err)
}
