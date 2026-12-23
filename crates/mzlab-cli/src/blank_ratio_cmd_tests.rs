use crate::plain::peak_area_cmd::run;

fn args(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

fn file(name: &str, h: f64) -> String {
    let f = std::env::temp_dir().join(format!("{}-{name}", std::process::id()));
    let body: Vec<String> = (0..=20)
        .map(|i| {
            let t = f64::from(i) * 0.1;
            format!("{t}\t{}", (h * (1.0 - (t - 1.0).abs())).max(0.0))
        })
        .collect();
    std::fs::write(&f, body.join("\n")).unwrap();
    f.to_str().unwrap().to_string()
}

#[test]
fn two_blanks_a_zero_one_and_a_missing_one() {
    let (s, b1, z) = (
        file("br_s.tsv", 1000.0),
        file("br_b1.tsv", 100.0),
        file("br_z.tsv", 0.0),
    );
    let o = run(args(&[
        &s,
        "--blank",
        &b1,
        "--blank",
        &z,
        "--blank",
        "/no/such/blank.csv",
        "--from",
        "0",
        "--to",
        "2",
    ]));
    assert_eq!(o.code, 0);
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert!((v["blanks"][0]["ratio"].as_f64().unwrap() - 10.0).abs() < 1e-9);
    assert_eq!(v["blanks"][1]["reason"], "blank area is zero or below");
    assert_eq!(v["blanks"][2]["reason"], "blank empty");
}

#[test]
fn help_and_bad_input_have_their_own_exits() {
    assert_eq!(run(args(&["--help"])).code, 0);
    assert_ne!(run(args(&["x.csv", "--from", "0"])).code, 0);
    let s = file("br_s2.tsv", 10.0);
    assert_ne!(
        run(args(&[
            &s,
            "--blank",
            &s,
            "--from",
            "0",
            "--to",
            "2",
            "--baseline",
            "nowhere"
        ]))
        .code,
        0
    );
}
