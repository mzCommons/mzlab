//! `ion glycan` as the user calls it: the document of the engine, the exits and the refusals.
use crate::execute;

fn run(a: &[&str]) -> crate::Outcome {
    let mut v = vec!["ion".to_string(), "glycan".to_string()];
    v.extend(a.iter().map(|s| s.to_string()));
    execute(&v)
}

#[test]
fn the_options_are_the_request_and_the_answer_is_the_engine_s() {
    let dir = std::env::temp_dir().join(format!("mzlab_glycan_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let ms2 = dir.join("ms2.txt");
    std::fs::write(&ms2, "292.1027 60\n274.0921 100\n").unwrap();
    let o = run(&[
        "656.2010",
        "--spectrum",
        ms2.to_str().unwrap(),
        "--set",
        "adducts=[M+H]+,[M+Na]+",
        "--set",
        "tol=8",
        "--set",
        "residues=Hex:0-4,NeuAc:0-2",
    ]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let body = r#"{"mz":656.2010,"peaks":[[292.1027,60],[274.0921,100]],"adducts":["[M+H]+","[M+Na]+"],"tol":8,"residues":"Hex:0-4,NeuAc:0-2"}"#;
    let want = mzlab_core::glycan::route(body).unwrap();
    assert!(want.contains("\"name\":\"Hex2NeuAc1\""), "{want}");
    assert_eq!(String::from_utf8(o.stdout).unwrap(), format!("{want}\n"));
    let req = dir.join("r.json");
    std::fs::write(&req, body).unwrap();
    let r = run(&["--request", req.to_str().unwrap()]);
    assert_eq!(String::from_utf8(r.stdout).unwrap(), format!("{want}\n"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn exits_are_pinned_and_no_candidate_is_an_answer() {
    assert_eq!(run(&["--help"]).code, 0);
    let none = run(&["301.2162"]);
    assert_eq!(none.code, 0);
    assert!(String::from_utf8(none.stdout)
        .unwrap()
        .contains("\"status\":\"none\""));
    for bad in [
        &[][..],
        &["x"],
        &["500", "600"],
        &["500", "--nope"],
        &["500", "--set", "tol"],
        &["500", "--set", "tol=a"],
        &["500", "--set", "x=1"],
        &["500", "--set", "residues=Hex"],
        &["500", "--set", "deriv=other"],
        &["500", "--set", "end=2-AB", "--set", "deriv=permethylated"],
    ] {
        assert_eq!(run(bad).code, 2, "{bad:?}");
    }
    assert_eq!(run(&["500", "--spectrum", "/nonexistent/s.txt"]).code, 4);
}
