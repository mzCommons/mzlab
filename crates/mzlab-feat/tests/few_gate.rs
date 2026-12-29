//! The numbers that let `table.match` keep the matches of a short record are those the levels judge them with (#9520).

#![cfg(feature = "flow_formula")]

use mzlab_lib::flowmatch::few;

#[test]
fn the_gate_of_the_search_is_that_of_the_levels() {
    let data: serde_json::Value =
        serde_json::from_str(include_str!("../data/livelli-1.json")).unwrap();
    let t = &data["profiles"]["mzlab"]["thresholds"];
    let of = |k: &str| t[k].as_f64().unwrap();
    assert_eq!(of("few_peaks_max"), few::FEW_PEAKS_MAX as f64);
    assert_eq!(of("few_shared_min"), few::FEW_SHARED_MIN as f64);
    assert_eq!(of("few_share_min"), few::FEW_SHARE_MIN);
    assert_eq!(of("few_explained_min"), few::FEW_EXPLAINED_MIN);
    assert_eq!(of("precursor_ppm_max"), few::FEW_PPM_MAX);
}
