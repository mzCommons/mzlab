//! A `.wiff` dropped without its `.scan`, in the module `sciex`: the document of the method of a sample (`wiff_metodo`, the same text as `mzlab-cli method`) and whether the
//! spectra are in a `.wiff2` (`wiff_needs2`, SCIEX OS), so the page asks for an mzML export. With its `.scan` the document comes from the session (`method`).
use js_sys::Function;
use mzlab_core::method::{Source, SrcFile};
use mzlab_core::ole::Ole;
use mzlab_core::readers::Limits;
use wasm_bindgen::prelude::*;

/// A `.wiff` is read whole to open its container; more than this is refused with phase `whole` and the sizes, as every reader does.
const WIFF_MAX: u64 = 192 << 20;

/// The bytes of the `.wiff` of `size` bytes, member 0 of `read`.
fn bytes(size: f64, read: &Function) -> mzlab_core::Result<Vec<u8>> {
    let whole = Limits {
        byte: WIFF_MAX,
        ..Limits::sito()
    };
    whole.fits(size as u64)?;
    Ok(crate::reading::from_js(read, 0, 0, size as usize)?.to_vec())
}

fn container(name: &str, size: f64, read: &Function) -> mzlab_core::Result<Ole> {
    Ole::open(bytes(size, read)?, name, &Limits::held())
}

/// `method/1` of `sample` of the `.wiff` of `size` bytes dropped without its `.scan` (`sha1` = its SHA-1 when known, `""` otherwise).
#[wasm_bindgen]
pub fn wiff_metodo(
    name: &str,
    size: f64,
    read: Function,
    sample: u32,
    sha1: &str,
) -> Result<String, JsValue> {
    let ole = container(name, size, &read).map_err(|e| crate::reading::error_json(&e))?;
    let src = Source {
        format: "sciex-wiff",
        files: vec![SrcFile {
            name: name.to_string(),
            sha1: (!sha1.is_empty()).then(|| sha1.to_string()),
            bytes: size as u64,
        }],
        sample: Some(sample),
    };
    Ok(mzlab_core::method_wiff::from_wiff(&ole, sample, &src))
}

/// True when the `.wiff` of `size` bytes keeps its spectra in a `.wiff2` (SCIEX OS), so the page asks for an mzML export instead of a `.wiff.scan`.
#[wasm_bindgen]
pub fn wiff_needs2(name: &str, size: f64, read: Function) -> Result<bool, JsValue> {
    let ole = container(name, size, &read).map_err(|e| crate::reading::error_json(&e))?;
    Ok(mzlab_core::wiff::listing::spectra_in_wiff2(&ole))
}

/// True when the page opens the `.wiff` of `size` bytes without a `.wiff.scan` (`wiff/embedded.rs`): it holds its own spectra, or it is a copy cut so early
/// that a `.wiff.scan` would not help, and the reader says so.
#[wasm_bindgen]
pub fn wiff_whole(name: &str, size: f64, read: Function) -> Result<bool, JsValue> {
    let data = bytes(size, &read).map_err(|e| crate::reading::error_json(&e))?;
    Ok(mzlab_core::wiff::embedded::opens_alone(data, name))
}
