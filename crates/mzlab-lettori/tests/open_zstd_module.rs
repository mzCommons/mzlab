//! Without a built-in decoder, supported zstd terms request the site's zstd module.
//! Unsupported Numpress + zstd combinations must identify the offending term.
#![cfg(all(feature = "aperti", not(feature = "zstd")))]

mod common;

use common::*;
use mzlab_core::readers::Limits;

fn first_scan(b: Vec<u8>) -> (String, String) {
    let mut l = mzlab_lettori::open(file_set("run.mzML", b), &Limits::sito()).unwrap();
    let e = l.scan(0, 0).map(|_| ()).expect_err("must refuse");
    (e.key.to_string(), format!("{:?}", e.params))
}

#[test]
fn plain_zstd_asks_for_the_zstd_module() {
    let (key, params) = first_scan(mzml_di(&scans(), Cod::Zstd, None));
    assert_eq!(key, "error.zstdModule");
    assert!(params.is_empty() || !params.contains("damaged"), "{params}");
}

#[test]
fn shuffled_and_dictionary_arrays_ask_for_the_zstd_module() {
    for term in ["MS:1003781", "MS:1003782"] {
        let (key, _) = first_scan(mzml_di(&scans(), Cod::ZstdTerm(term), None));
        assert_eq!(key, "error.zstdModule", "{term}");
    }
}

#[test]
fn unsupported_numpress_zstd_terms_are_named() {
    for term in ["MS:1003783", "MS:1003784", "MS:1003785"] {
        let (key, params) = first_scan(mzml_di(&scans(), Cod::ZstdTerm(term), None));
        assert_eq!(key, "err.file.mzmlCompression", "{term}");
        assert!(params.contains(term), "{params}");
    }
}
