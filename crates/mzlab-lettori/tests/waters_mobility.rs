#![cfg(feature = "waters")]
//! A Waters function summed over its drift bins or its SONAR quadrupole positions says so: the notice of the method document and the `acquisition` field.
mod common_waters;
use common_waters::*;
use mzlab_core::readers::Limits;

const PARENT: &str = "Function Parameters - Function 1 - TOF PARENT FUNCTION\r\n";
const MOBILITY: &str = "[MOBILITY]\r\nMaintain Mobility Separation\t\t\tYES\r\n";

/// The places of the mobility and SONAR notices with `extern_inf` in the folder.
fn notices(extern_inf: &str) -> Vec<String> {
    let mut f = folder_file();
    f.push(("_extern.inf".into(), extern_inf.as_bytes().to_vec()));
    let mut l = mzlab_lettori::open_bare(file_set(f), &Limits::sito())
        .unwrap_or_else(|e| panic!("{}", e.key));
    let head = l.mzml_header(0).unwrap().unwrap();
    let method = |(k, _): &&(String, String)| k == "mzLab method/1";
    let doc = &head.run_params.iter().find(method).unwrap().1;
    let v: serde_json::Value = serde_json::from_str(doc).unwrap();
    let warnings = v["warnings"].as_array().cloned().unwrap_or_default();
    warnings
        .iter()
        .filter_map(|w| w["place"].as_str()?.split_once(": "))
        .map(|(_, what)| what.to_string())
        .filter(|p| p.contains("mobility") || p.contains("SONAR"))
        .collect()
}

#[test]
fn an_ion_mobility_function_says_so_by_its_title_or_its_parameters() {
    let title = "Function Parameters - Function 1 - MOBILITY FAST DDA FUNCTION\r\n";
    assert_eq!(notices(title), ["ion mobility"]);
    assert_eq!(notices(&format!("{PARENT}{MOBILITY}")), ["ion mobility"]);
}

#[test]
fn without_mobility_there_is_no_notice() {
    assert!(notices(PARENT).is_empty());
    let no = MOBILITY.replace("YES", "NO");
    assert!(notices(&format!("{PARENT}{no}UseSONARMode\t\tFALSE\r\n")).is_empty());
}

#[test]
fn a_sonar_function_has_its_own_notice() {
    let t = format!("{PARENT}{MOBILITY}UseSONARMode\t\t\t\t\tTRUE\r\n");
    assert_eq!(notices(&t), ["SONAR quadrupole position"]);
}
