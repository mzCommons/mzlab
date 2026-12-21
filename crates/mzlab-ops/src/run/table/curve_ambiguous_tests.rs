//! A quadratic line whose turning point lies inside the range of the standards: a signal then matches two concentrations. The value stays the
//! same as before, the note, the log row and the warning say it.

use super::{line, note_of, run};
use mzlab_core::json::Value;

/// Standards at 1, 2, 3 and 4 on y = (x - 2)^2 + 1; the unknown u1 (1.25) matches 1.5 and 2.5, u2 (4) only 3.73 (the other root is below the range).
fn data() -> (String, String) {
    let mut resp = String::from("sample,name,area\n");
    let mut stds = String::from("sample,concentration,role\n");
    for (i, x) in [1.0f64, 2.0, 3.0, 4.0].iter().enumerate() {
        resp += &format!("s{i},A,{}\n", (x - 2.0).powi(2) + 1.0);
        stds += &format!("s{i},{x},standard\n");
    }
    resp += "u1,A,1.25\nu2,A,4\n";
    stds += "u1,,sample\nu2,,sample\n";
    (resp, stds)
}

#[test]
fn a_signal_with_two_roots_in_the_range_is_flagged_and_keeps_its_value() {
    let (resp, stds) = data();
    let (doc, csv, warn) = run(&[("model", "quadratic"), ("weight", "1")], &resp, &stds);
    assert_eq!(note_of(line(&csv, "A,u1,")), "ambiguous_root");
    assert!(
        warn.contains(&"warn.flow.curve.ambiguous".to_string()),
        "{warn:?}"
    );
    let log = doc.get("log").unwrap().arr();
    let row = log
        .iter()
        .find(|l| l.get("reason").and_then(Value::str) == Some("ambiguous_root"))
        .unwrap();
    assert_eq!(row.get("sample").and_then(Value::str), Some("u1"));
    let roots: Vec<f64> = row
        .get("note")
        .and_then(Value::str)
        .unwrap()
        .split(" | ")
        .map(|r| r.parse().unwrap())
        .collect();
    assert!(
        (roots[0] - 1.5).abs() < 1e-9 && (roots[1] - 2.5).abs() < 1e-9,
        "{roots:?}"
    );
    // the one root below the range is not an ambiguity; the standards are never flagged
    assert_ne!(note_of(line(&csv, "A,u2,")), "ambiguous_root");
    assert!(csv
        .lines()
        .filter(|l| l.contains(",standard,"))
        .all(|l| note_of(l) != "ambiguous_root"));
}

#[test]
fn a_line_is_never_ambiguous() {
    let (resp, stds) = data();
    let (_, csv, warn) = run(&[("model", "linear")], &resp, &stds);
    assert!(!csv.contains("ambiguous_root") && !warn.iter().any(|w| w.ends_with("ambiguous")));
}
