use serde_json::{json, Value};

use crate::extract::tests::{dir, run};

// Invented records, not from any real source.
const LIB: &str = "Name: Alpha\nPrecursorMZ: 177.1022\nPrecursor_type: [M+H]+\nIon_mode: P\nLab_code: 7\nNum Peaks: 2\n60.5 100\n70.5 4\n\nName: Beta\nPrecursor_type: [M-H]-\nFormula: C10H12N2O\nNum Peaks: 2\n80.5 9\n50.5 100\n\n";

#[test]
fn checks_corrects_and_never_writes_over_the_library() {
    let d = dir("libedit");
    let (f, o) = (d.join("a.msp"), d.join("b.msp"));
    std::fs::write(&f, LIB).unwrap();
    let (f, o) = (
        f.to_string_lossy().into_owned(),
        o.to_string_lossy().into_owned(),
    );
    let doc = |a: &[&str]| -> Value {
        let mut v = vec!["lib", "edit", f.as_str()];
        v.extend(a);
        let r = run(&v);
        assert_eq!(r.code, 0, "{}", r.stderr);
        serde_json::from_slice(&r.stdout).unwrap()
    };
    let v = doc(&["--json"]);
    assert_eq!(
        (&v["schema"], &v["changed"]),
        (&json!("msp-edit/1"), &json!(0))
    );
    assert_eq!(v["issues"], json!({"precursor": 1, "order": 1}));

    let v = doc(&[
        "--fix",
        "--edit",
        "1:name=Gamma: 2=3",
        "--min-rel",
        "5",
        "--rows",
        "changed",
        "--limit",
        "1",
        "--out",
        &o,
    ]);
    assert_eq!(
        (
            &v["changed"],
            &v["matching"],
            v["rows"].as_array().unwrap().len()
        ),
        (&json!(2), &json!(2), 1)
    );
    let text = std::fs::read_to_string(&o).unwrap();
    assert!(text.starts_with("Name: Gamma: 2=3\nPrecursorMZ: 177.1022\nPrecursor_type: [M+H]+\nIon_mode: P\nLab_code: 7\nNum Peaks: 1\n60.5 100\n\n"), "{text}");
    assert!(
        text.contains("Ion_mode: N\nNum Peaks: 2\n50.5 100\n80.5 9\n"),
        "{text}"
    );
    // the option says the same as the plan, and wins over it
    let plan = d.join("plan.json");
    std::fs::write(
        &plan,
        r#"{"fix": true, "filter": {"polarity": "positive"}}"#,
    )
    .unwrap();
    let plan = plan.to_string_lossy().into_owned();
    assert_eq!(doc(&["--plan", &plan])["rows"][1]["why"], "polarity");
    assert_eq!(
        doc(&["--plan", &plan, "--polarity", "negative"])["rows"][0]["why"],
        "polarity"
    );

    let code = |a: &[&str]| run(a).code;
    assert_eq!(code(&["lib", "edit", &f, "--out", &f]), 2);
    assert_eq!(std::fs::read_to_string(&f).unwrap(), LIB);
    assert_eq!(code(&["lib", "edit", &f, "--edit", "9:name=x"]), 2);
    assert_eq!(code(&["lib", "edit", &f, "--edit", "name=x"]), 2);
    assert_eq!(code(&["lib", "edit", &plan]), 4);
    assert_eq!(code(&["lib", "edit", "/no/such.msp"]), 4);
    assert_eq!(code(&["lib", "edit", &f, "--out", "/no/such/dir/x.msp"]), 6);
    let _ = std::fs::remove_dir_all(d);
}
