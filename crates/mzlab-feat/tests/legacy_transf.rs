//! The list of transformations of mzFinder in Rust (`legacy::transf`) against the frozen answers of the former Python engine:
//! the rows, the rules that the list adds to `TP_Mine/data/regole_tp_3.json`, the `lit:` references and the error texts.

use mzlab_feat::hypo::Rules;
use mzlab_feat::legacy::transf;
use serde_json::Value;

fn counts(v: &Value) -> Vec<(String, i64)> {
    v.as_object()
        .unwrap()
        .iter()
        .map(|(k, n)| (k.clone(), n.as_i64().unwrap()))
        .collect()
}

fn flat(c: &mzlab_feat::hypo::Counts) -> Vec<(String, i64)> {
    c.iter().map(|(k, n)| (k.clone(), *n)).collect()
}

#[test]
fn transformations_match_python() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let golden: Value = serde_json::from_slice(
        &std::fs::read(root.join("tests/golden/finder_transf.json")).unwrap(),
    )
    .unwrap();
    let base = std::fs::read(root.join("TP_Mine/data/regole_tp_3.json")).unwrap();
    let base_rules = Rules::parse(&base).unwrap().rules;
    let n_base = base_rules.len();
    for case in golden["cases"].as_array().unwrap() {
        let (name, text) = (
            case["name"].as_str().unwrap(),
            case["text"].as_str().unwrap(),
        );
        if let Some(e) = case.get("error") {
            assert_eq!(
                transf::merge(&base, text).unwrap_err(),
                e.as_str().unwrap(),
                "{name}"
            );
            continue;
        }
        let rows = transf::parse(text).unwrap();
        let want = case["rows"].as_array().unwrap();
        assert_eq!(rows.len(), want.len(), "{name}: rows");
        for (r, w) in rows.iter().zip(want) {
            assert_eq!(r.name, w["name"].as_str().unwrap(), "{name}");
            assert_eq!(r.delta, counts(&w["delta"]), "{name}: {}", r.name);
            assert_eq!(r.comment, w["comment"].as_str().unwrap(), "{name}");
        }
        let merged = Rules::parse(&transf::merge(&base, text).unwrap())
            .unwrap()
            .rules;
        let new = &merged[n_base..];
        let want = case["new"].as_array().unwrap();
        assert_eq!(new.len(), want.len(), "{name}: new rules");
        for (r, w) in new.iter().zip(want) {
            assert_eq!(r.id, w["name"].as_str().unwrap(), "{name}");
            assert_eq!(flat(&r.delta), counts(&w["delta"]), "{name}: {}", r.id);
        }
        // the shipped rules already have literature rows: only those the list sets or changes count
        let lit: Vec<_> = merged
            .iter()
            .filter(|r| r.level == 2)
            .filter(|r| {
                !base_rules
                    .iter()
                    .any(|b| b.id == r.id && b.source == r.source)
            })
            .collect();
        let want = case["literature"].as_array().unwrap();
        assert_eq!(lit.len(), want.len(), "{name}: literature");
        for w in want {
            let d = counts(&w["delta"]);
            let r = merged.iter().find(|r| flat(&r.delta) == d).unwrap();
            assert_eq!(
                r.source,
                format!("lit:{}", w["source"].as_str().unwrap()),
                "{name}"
            );
        }
    }
}

#[test]
fn describe_rows_for_the_table() {
    let t = "# header\nhydroxylation;+O;one oxygen\n#loss of CO;-CO\n# just a note\nbad;+Zz9\nx;-Cl+H;lit: Doe 2020\n\n#nonsense;";
    let v: Value = serde_json::from_str(&transf::describe(t)).unwrap();
    let rows = v["rows"].as_array().unwrap();
    let key = |r: &Value| (r["line"].as_i64().unwrap(), r["on"].as_bool().unwrap());
    assert_eq!(
        rows.iter().map(key).collect::<Vec<_>>(),
        [(1, true), (2, false), (4, true), (5, true)]
    );
    assert_eq!(rows[0]["change"], "+O");
    assert_eq!(rows[0]["class"], "oxidation");
    assert!((rows[0]["dm"].as_f64().unwrap() - 15.9949).abs() < 1e-4);
    assert_eq!(rows[1]["class"], "loss");
    assert!(rows[2]["error"].is_string());
    assert_eq!(rows[3]["class"], "halogen");
    assert_eq!(rows[3]["lit"], true);
}

#[test]
fn an_old_base_rules_file_is_refused_with_the_rules_version_key() {
    let old = br#"{"format":"regole_tp","version":2,"default_profile":"x","profiles":{}}"#;
    assert_eq!(
        transf::merge(old, "").unwrap_err(),
        "error.hypo.rulesVersion"
    );
}

/// The m/z looked for in a parent with the list `text`, one reaction; `groups` as the page knows them.
fn looked_for(text: &str, groups: Option<&[String]>) -> Vec<String> {
    let base = include_bytes!("../../../TP_Mine/data/regole_tp_3.json");
    let rules = Rules::parse(&transf::merge(base, text).unwrap()).unwrap();
    let inputs = mzlab_feat::hypo::Inputs {
        parent: "C16H21NO2S",
        suspects: None,
        families: &[],
        imported: &[],
        fragments: &[],
        groups,
    };
    let one = mzlab_feat::hypo::HypoParams {
        max_steps: 1,
        ..Default::default()
    };
    let found = mzlab_feat::hypo::generate(&rules, &inputs, &one).unwrap();
    found.hyps.into_iter().map(|h| h.formula).collect()
}

#[test]
fn a_change_the_user_asks_for_is_always_looked_for() {
    let has = |v: Vec<String>, f: &str| v.iter().filter(|x| *x == f).count() == 1;
    // the shipped rule of this change needs a saturated ring, so it is off without a structure
    assert!(!has(looked_for("", None), "C12H15NOS"));
    assert!(has(looked_for("mine;-C4H6O", None), "C12H15NOS"));
    // the shipped rules need an alkyl group or no structure at all
    let none: [String; 0] = [];
    assert!(!has(looked_for("", Some(&none)), "C15H19NO2S"));
    assert!(has(looked_for("mine;-CH2", Some(&none)), "C15H19NO2S"));
    assert!(has(looked_for("mine;-SO2", Some(&none)), "C16H21N"));
    // the name of the shipped rule means that rule, with its condition
    assert!(!has(looked_for("loss of SO2;-SO2", Some(&none)), "C16H21N"));
    // a change that is always on stays one hypothesis
    assert!(has(looked_for("mine;+O", None), "C16H21NO3S"));
}

#[test]
fn every_character_of_a_change_counts() {
    let d = |t: &str| transf::parse_delta(t);
    let oh = vec![("H".to_string(), -2), ("O".to_string(), 1)];
    for minus in ['-', '\u{2212}', '\u{2013}', '\u{2010}'] {
        assert_eq!(d(&format!("+O{minus}H2")).unwrap(), oh);
        assert_eq!(d(&format!("{minus}H2 + O")).unwrap(), oh);
    }
    assert_eq!(d("+(CH2)2").unwrap(), d("+C2H4").unwrap());
    for bad in ["+O?", "+C!H2", "%+N", "+2O", "+("] {
        assert!(d(bad).is_err(), "{bad}");
    }
}
