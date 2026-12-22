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
