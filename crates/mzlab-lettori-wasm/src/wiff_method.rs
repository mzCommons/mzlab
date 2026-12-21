//! `wiff_needs2` of the module `sciex`: whether a `.wiff` dropped without its `.scan` keeps its spectra in a `.wiff2` (SCIEX OS), so the page asks for an mzML export. The
//! document of the method of a `.wiff` is the module `sciexmetodo` (`sciexmetodo.rs`): the text of it is 38 kB the readers module does not carry.
use js_sys::Function;
use mzlab_core::ole::Ole;
use wasm_bindgen::prelude::*;

/// A `.wiff` is read whole to open its container; more than this is refused with phase `whole` and the sizes, as every reader does.
const WIFF_MAX: u64 = 192 << 20;

fn fail(e: &mzlab_core::Error) -> JsValue {
    JsValue::from_str(&e.to_json())
}

/// True when the `.wiff` of `size` bytes keeps its spectra in a `.wiff2` (SCIEX OS), so the page asks for an mzML export instead of a `.wiff.scan`.
#[wasm_bindgen]
pub fn wiff_needs2(name: &str, size: f64, read: Function) -> Result<bool, JsValue> {
    let whole = mzlab_core::readers::Limits {
        byte: WIFF_MAX,
        ..mzlab_core::readers::Limits::sito()
    };
    whole.fits(size as u64).map_err(|e| fail(&e))?;
    let data = crate::reading::from_js(&read, 0, 0, size as usize)
        .map_err(|e| fail(&e))?
        .to_vec();
    let ole = Ole::open(data, name, &mzlab_core::readers::Limits::held()).map_err(|e| fail(&e))?;
    Ok(mzlab_core::wiff::listing::spectra_in_wiff2(&ole))
}
