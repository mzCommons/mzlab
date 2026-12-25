//! An XML comment before the run that names a `<spectrum` is not a scan: the scan list shows the real scans with their own retention times.
//! Synthetic file written here, no lab data.

#[path = "shared/mzml_tic.rs"]
mod mzml_tic;

use mzlab_core::idxread::Index;
use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::routes::{Query, Routes};
use mzlab_core::upload::prepare;
use mzml_tic::spectrum;
use serde_json::Value;

#[test]
fn a_comment_that_names_a_spectrum_before_the_run_is_not_a_scan() {
    let body = [
        spectrum(0, Some(5.0), &[100.0, 200.0], &[10.0, 20.0]),
        spectrum(1, Some(6.0), &[100.0], &[1.0]),
    ]
    .concat();
    let xml = format!(
        r#"<?xml version="1.0" encoding="utf-8"?><mzML xmlns="http://psi.hupo.org/ms/mzml" version="1.1.0"><cvList count="1"><cv id="MS" fullName="x" version="1" URI="x"/></cvList><!-- c <spectrum --><run id="r"><spectrumList count="2">{body}</spectrumList></run></mzML>"#
    );
    let mut src = xml.clone().into_bytes();
    let p = prepare(&mut src, xml.len() as u64, "t.mzML").unwrap();
    let (idx, _) = build_mzml_to_vec(&p.table, xml.as_bytes(), 64 << 20).unwrap();
    let len = idx.len() as u64;
    let mut r = Routes::new(Index::open(idx, len).unwrap());
    let text = r
        .handle("/api/scanlist", &Query::parse("k=0&level=1"))
        .unwrap()
        .unwrap();
    let v: Value = serde_json::from_str(&text).unwrap();
    let rt: Vec<f64> = v["rt"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_f64().unwrap())
        .collect();
    assert_eq!(rt, [0.5, 1.0], "{v}");
}
