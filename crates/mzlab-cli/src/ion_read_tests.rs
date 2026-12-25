//! Tests of `mzlab-cli ion read`: the answer is the core's `read/1`, readings come ranked, and a text with none exits 2.

use crate::execute;

fn run(a: &[&str]) -> crate::Outcome {
    execute(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>())
}

#[test]
fn a_formula_and_a_number_have_readings() {
    let o = run(&["ion", "read", "C9H8O4"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let s = String::from_utf8(o.stdout).unwrap();
    assert!(s.contains("\"schema\":\"read/1\""), "{s}");
    assert!(s.contains("\"kind\":\"formula\""), "{s}");
}

#[test]
fn the_answer_is_the_cores_for_the_same_request() {
    let o = run(&[
        "ion",
        "read",
        "m/z 305.1",
        "--set",
        "res=hr",
        "--set",
        "pol=-",
    ]);
    let want = mzlab_core::textread::route(r#"{"text":"m/z 305.1","hr":true,"pol":-1}"#).unwrap();
    assert_eq!(String::from_utf8(o.stdout).unwrap(), format!("{want}\n"));
}

#[test]
fn want_keeps_only_the_asked_kinds() {
    let o = run(&["ion", "read", "250.8-251.5", "--set", "want=range"]);
    let s = String::from_utf8(o.stdout).unwrap();
    assert!(
        s.contains("\"kind\":\"range\"") && !s.contains("\"kind\":\"expr\""),
        "{s}"
    );
}

#[test]
fn a_name_alone_is_looked_up_in_the_catalogue_and_the_lists() {
    let ask = |t: &str| run(&["ion", "read", t, "--set", "want=name"]);
    let o = ask("imidacloprid [M+Na]+");
    let s = String::from_utf8(o.stdout).unwrap();
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(s.starts_with("{\"schema\":\"read/1\""), "{s}");
    assert!(
        s.contains("\"formula\":\"C9H10ClN5O2\",\"adduct\":\"[M+Na]+\"")
            && s.contains("\"exact\":true"),
        "{s}"
    );
    assert_eq!(ask("zzqqxx").code, 2);
}

#[test]
fn no_valid_reading_exits_2_with_the_answer() {
    let o = run(&["ion", "read", "((("]);
    assert_eq!(o.code, 2);
    assert!(String::from_utf8(o.stdout).unwrap().contains("\"error\""));
}

#[test]
fn bad_arguments_are_usage_errors() {
    assert_eq!(run(&["ion", "read"]).code, 2);
    assert_ne!(run(&["ion", "read", "1", "--set", "ans=x"]).code, 0);
    assert_ne!(run(&["ion", "read", "1", "--bogus"]).code, 0);
}

/// An invented table of four rows: the name with a comma is quoted, one m/z is missing.
const TABLE: &str = "id,name,mz,rt,area\n1,\"Glycol, poly\",305.12,4.2,900\n2,Caffeine,195.0877,,1200\n3,Unknown,,5.5,40\n4,Acide benzo\u{ef}que,123.0441,4.0,5000\n";

fn table(tag: &str) -> String {
    let p = std::env::temp_dir().join(format!("mzlab-ion-read-{tag}-{}.csv", std::process::id()));
    std::fs::write(&p, TABLE).unwrap();
    p.to_str().unwrap().to_string()
}

#[test]
fn rows_of_a_table_are_filtered_by_the_rule_of_the_page() {
    let f = table("json");
    let keep = |q: &str| {
        let o = run(&["ion", "read", q, "--rows", &f]);
        assert_eq!(o.code, 0, "{q}: {}", o.stderr);
        let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
        assert_eq!(v["schema"], "rowfilter/1");
        v["keep"].to_string()
    };
    assert_eq!(keep("poly glycol"), "[0]");
    assert_eq!(keep("mz > 150"), "[0,1]");
    assert_eq!(keep("rt 4-5"), "[0,3]");
    assert_eq!(keep("305.12 5 ppm"), "[0]");
    assert_eq!(keep("area > 1000 benzoique"), "[3]");
    assert_eq!(keep("nothing"), "[]");
    let o = run(&["ion", "read", "mz >", "--rows", &f]);
    assert_eq!(o.code, 2);
    assert!(String::from_utf8(o.stdout)
        .unwrap()
        .contains("\"keep\":[0,1,2,3]"));
    std::fs::remove_file(&f).unwrap();
}

#[test]
fn format_csv_gives_back_the_lines_of_the_file() {
    let f = table("csv");
    let o = run(&["ion", "read", "rt 4-5", "--rows", &f, "--format", "csv"]);
    let lines: Vec<&str> = TABLE.lines().collect();
    let want = format!("{}\n{}\n{}\n", lines[0], lines[1], lines[4]);
    assert_eq!(String::from_utf8(o.stdout).unwrap(), want);
    // a column named by hand; one that is not there is a usage error that lists the columns
    let o = run(&["ion", "read", "mz > 1000", "--rows", &f, "--set", "mz=area"]);
    assert!(String::from_utf8(o.stdout)
        .unwrap()
        .contains("\"keep\":[1,3]"));
    let o = run(&[
        "ion",
        "read",
        "mz > 1000",
        "--rows",
        &f,
        "--set",
        "mz=height",
    ]);
    assert_eq!(o.code, 2, "{}", o.stderr);
    std::fs::remove_file(&f).unwrap();
    assert_eq!(run(&["ion", "read", "a", "--rows", &f]).code, 4);
    assert_eq!(run(&["ion", "read", "a", "--format", "csv"]).code, 2);
}

#[test]
fn a_table_with_decimal_commas_is_filtered_by_its_numbers() {
    let f = table("comma");
    let saved = TABLE.replace(',', ";").replace('.', ",");
    std::fs::write(&f, format!("sep=;\n{saved};;;\n")).unwrap();
    for (typed, want) in [
        ("305.12 5 ppm", "[0]"),
        ("mz > 150", "[0,1]"),
        ("rt 4-5", "[0,3]"),
    ] {
        let o = run(&["ion", "read", typed, "--rows", &f]);
        let out = String::from_utf8(o.stdout).unwrap();
        assert!(
            out.contains(&format!("\"rows\":4,\"keep\":{want}")),
            "{typed}: {out}"
        );
    }
    std::fs::remove_file(&f).unwrap();
}
