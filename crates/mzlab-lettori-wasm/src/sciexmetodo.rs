//! The module `sciexmetodo` of the page: the document of the method (`method/1`) of a sample of a `.wiff` (`mzlab_core::method_wiff::from_wiff_noted`, the same text as
//! `mzlab-cli method`). The `sciex` readers module is built without it (38 kB, a request the page makes once per file) and answers `{"defer": "sciexmetodo", ...}`: the page
//! loads this module in the background when it opens a `.wiff` and calls `wiff_metodo_pair` with those arguments at the first request. The page's `read(member, offset, length)`
//! callback reads the `.wiff` by sector, as the reader does.
use js_sys::Function;
use mzlab_core::idxread::ReadAt;
use mzlab_core::method::{Source, SrcFile};
use mzlab_core::ole::Ole;
use mzlab_core::readers::Limits;
use wasm_bindgen::prelude::*;

/// A `.wiff` dropped alone is read whole to open its container; more than this is refused with phase `whole` and the sizes, as every reader does.
const WIFF_MAX: u64 = 192 << 20;

fn fail(e: &mzlab_core::Error) -> JsValue {
    JsValue::from_str(&e.to_json())
}

/// The name of this module (as `family()` of the readers modules).
#[wasm_bindgen]
pub fn family() -> String {
    "sciexmetodo".into()
}

/// `method/1` of `sample` of the `.wiff` of `size` bytes dropped without its `.scan` (`sha1` = its SHA-1 when known, `""` otherwise); member 0 of `read`.
#[wasm_bindgen]
pub fn wiff_metodo(
    name: &str,
    size: f64,
    read: Function,
    sample: u32,
    sha1: &str,
) -> Result<String, JsValue> {
    let whole = Limits {
        byte: WIFF_MAX,
        ..Limits::sito()
    };
    whole.fits(size as u64).map_err(|e| fail(&e))?;
    let mut data = vec![0u8; size as usize];
    crate::jsmember::member(&read, 0, size as u64)
        .read_at(0, &mut data)
        .map_err(|e| fail(&e))?;
    let ole = Ole::open(data, name, &Limits::held()).map_err(|e| fail(&e))?;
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

/// `method/1` of a sample of the `.wiff` that is member `member` of `read` (`size` bytes) with its `.wiff.scan` of `scan` bytes: the arguments the `sciex` module gave
/// (`sample` = the sample the document is read from, `guessed` = the scan block version read by the nearest layout, 0 for none). `sha1` is the SHA-1 of the `.wiff` when
/// the page knows it (`""`: read from the file).
#[wasm_bindgen]
pub fn wiff_metodo_pair(
    name: &str,
    size: f64,
    read: Function,
    member: u32,
    sample: u32,
    sha1: &str,
    scan: f64,
    guessed: u32,
) -> Result<String, JsValue> {
    let known = (!sha1.is_empty()).then(|| sha1.to_string());
    let src = Box::new(crate::jsmember::member(&read, member, size as u64));
    let ole = mzlab_core::wiff::container_partial(src, size as u64, name, &Limits::held())
        .map_err(|e| fail(&e))?
        .with_sha1(known);
    let source = Source {
        format: "sciex-wiff",
        files: vec![
            SrcFile {
                name: name.to_string(),
                sha1: Some(ole.sha1_hex()),
                bytes: 0,
            },
            SrcFile {
                name: format!("{name}.scan"),
                sha1: None,
                bytes: scan as u64,
            },
        ],
        sample: Some(sample),
    };
    Ok(mzlab_core::method_wiff::from_wiff_noted(
        &ole,
        sample,
        &source,
        guessed as usize,
    ))
}
