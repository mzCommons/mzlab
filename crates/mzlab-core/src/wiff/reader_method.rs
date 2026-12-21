//! What `WiffReader::method` hands over: the source of the document, or (build without core feature `wiff-method`, the `sciex` readers module)
//! the arguments for the lazy `sciexmetodo` module to write it.

#[cfg(feature = "wiff-method")]
use super::reader::WiffReader;
#[cfg(feature = "wiff-method")]
use crate::method::{Source, SrcFile};

/// The answer of `method` in a build without the text of the document: `{"defer":"sciexmetodo","name":..,"sample":..,"scan":..,"guessed":..}`, the arguments of
/// `wiff_metodo_pair` of that module (the `.scan` length and the block version read by the nearest layout; the SHA-1 of the `.wiff` is its own).
#[cfg(not(feature = "wiff-method"))]
pub(super) fn defer_json(name: &str, sample: u32, scan: u64, guessed: usize) -> String {
    use crate::method::{obj, V};
    let n = |x: f64| Some(V::Num(x));
    obj(vec![
        ("defer", Some(V::s("sciexmetodo"))),
        ("name", Some(V::s(name))),
        ("sample", n(f64::from(sample))),
        ("scan", n(scan as f64)),
        ("guessed", n(guessed as f64)),
    ])
    .map_or_else(String::new, |d| d.json())
}

/// `origine` of the document of injection `sample`.
#[cfg(feature = "wiff-method")]
pub(super) fn source(l: &WiffReader, sample: u32) -> Source {
    let file = |name: String, sha1: Option<String>, bytes: u64| SrcFile { name, sha1, bytes };
    Source {
        format: "sciex-wiff",
        files: vec![
            file(l.name.clone(), Some(l.ole.sha1_hex()), 0),
            file(format!("{}.scan", l.name), None, l.scan_len),
        ],
        sample: Some(sample),
    }
}
