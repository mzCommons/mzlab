//! A scan of an mzML with no `MS:1000285` (total ion current) is listed with the sum of its points, the value the TIC trace already
//! uses, not with 0; a scan that states its own total keeps it. Synthetic file written here, no lab data.

#[path = "shared/mzml_tic.rs"]
mod mzml_tic;

use mzlab_core::idxread::Index;
use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::routes::{Query, Routes};
use mzlab_core::upload::prepare;
use mzml_tic::spectrum;
use serde_json::Value;

#[test]
fn the_scan_list_sums_the_points_when_the_header_has_no_total() {
    let body = [
        spectrum(0, None, &[100.0, 200.0, 300.0], &[10.0, 2000.5, 30.25]),
        spectrum(1, Some(777.0), &[100.0, 200.0], &[1.0, 2.0]),
        spectrum(2, None, &[150.0], &[7.0]),
    ]
    .concat();
    let xml = format!(
        r#"<?xml version="1.0" encoding="utf-8"?><mzML xmlns="http://psi.hupo.org/ms/mzml" version="1.1.0"><cvList count="1"><cv id="MS" fullName="x" version="1" URI="x"/></cvList><run id="r"><spectrumList count="3">{body}</spectrumList></run></mzML>"#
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
    let tic: Vec<f64> = v["tic"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_f64().unwrap())
        .collect();
    assert_eq!(tic, [2040.75, 777.0, 7.0], "{v}");
}
