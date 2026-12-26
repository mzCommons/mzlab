//! CCS differences on synthetic library hits.
use super::*;

#[test]
fn ccs_is_per_spectrum_and_does_not_change_scores_or_order() {
    use mzlab_lib::libmatch_req::match_text;
    let set = LibSet::new(vec![open(
        &[
            sp("One [CCS=100]", KA, 200.1, &MZ_A, &IT_A),
            sp("Two [CCS=200 Å²]", KA, 200.1, &MZ_A, &IT_A),
            sp("Three", KB, 200.1, &MZ_A, &IT_A),
        ],
        None,
    )])
    .unwrap();
    let mut req = serde_json::json!({"prec":200.1, "pol":1, "mz":MZ_A, "it":IT_A});
    let original = match_text(&set, &req.to_string()).unwrap();
    assert!(!original.contains("ccs_delta_pct"));
    req["ccs"] = 150.into();
    let mut result: Value =
        serde_json::from_str(&match_text(&set, &req.to_string()).unwrap()).unwrap();
    let schema =
        serde_json::from_str(include_str!("../../../../docs/schemi/libmatch-1.json")).unwrap();
    check(&result, &schema, "$");
    let mut seen = 0;
    for compound in result["compounds"].as_array_mut().unwrap() {
        for hit in compound["spectra"].as_array_mut().unwrap() {
            let expected = match hit["accession"].as_str().unwrap() {
                s if s.starts_with("ACC-One") => Some(Value::from(50.0)),
                s if s.starts_with("ACC-Two") => Some(Value::from(-25.0)),
                _ => None,
            };
            assert_eq!(
                hit.as_object_mut().unwrap().remove("ccs_delta_pct"),
                expected
            );
            seen += 1;
        }
    }
    assert_eq!(seen, 3);
    assert_eq!(result, serde_json::from_str::<Value>(&original).unwrap());
    req["ccs"] = 0.into();
    assert!(match_text(&set, &req.to_string()).is_err());
    for name in [
        "[CCS=0]",
        "[CCS=NaN]",
        "[CCS=-1]",
        "[CCS=10 ms]",
        "[CCS=1][CCS=2]",
    ] {
        assert_eq!(mzlab_lib::matchres::reference_ccs(name), None);
    }
}

#[test]
fn msp_ccs_is_retained_only_for_a_valid_cross_section() {
    use mzlab_lib::parse::{parse_all, Format};
    for (field, expected) in [
        ("CCS: 100", Some(100.0)),
        ("Collision Cross Section: 120 Å²", Some(120.0)),
        ("CCS: -1", None),
        ("CCS: 20 ms", None),
        ("CCS: 10] extra", None),
    ] {
        let input =
            format!("Name: Synthetic\n{field}\nPrecursorMZ: 200\nNum Peaks: 2\n80 10\n90 20\n");
        let (records, _) = parse_all(Format::Msp, input.as_bytes());
        assert_eq!(
            mzlab_lib::matchres::reference_ccs(&records[0].meta.name),
            expected
        );
    }
}
