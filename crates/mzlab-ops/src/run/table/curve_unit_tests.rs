//! Standards, QCs and samples written in more than one concentration unit.

use mzlab_core::json::Value;

use super::{close, line, log_has, p, run};
use crate::run::table::curve::curve_text;

/// A dilution series named in ppb and ppm: the unit most standards have, each conversion in the log; a QC in a third unit has its accuracy.
#[test]
fn standards_in_several_mass_units_make_one_line() {
    let r = "sample,name,area\ns1,A,50\ns2,A,100\ns3,A,500\nq,A,200\nu,A,300\n";
    let head = "sample;level;concentration;unit;role\n";
    let rest = "s2;;1;ppm;standard\ns3;;5;ppm;standard\n";
    let mixed = format!("{head}s1;;500;ppb;standard\n{rest}q;;2000;\u{b5}g/L;qc\n");
    let plain = format!("{head}s1;;0.5;ppm;standard\n{rest}q;;2;ppm;qc\n");
    let ((doc, csv, warn), (one, want, _)) = (run(&[], r, &mixed), run(&[], r, &plain));
    assert_eq!(csv, want);
    assert_eq!(doc.get("curves"), one.get("curves"));
    assert!(log_has(
        &doc,
        "applied",
        "unit_converted",
        "500 ppb -> 0.5 ppm"
    ));
    let q: Vec<&str> = line(&csv, "A,q,").split(',').collect();
    close(q[9].parse().unwrap(), 100.0);
    // the QC is still told: its amount is not in the unit it was written in
    assert!(
        warn.contains(&"warn.flow.curve.unit".to_string()),
        "{warn:?}"
    );
}

const AREAS: &str = "sample,name,area\ns1,A,50\ns2,A,100\ns3,A,500\nq,A,200\nu,A,300\n";

/// The standards table of `AREAS`: the three standards and the QC as `amount;unit`.
fn table(rows: [&str; 4]) -> String {
    let [a, b, c, q] = rows;
    format!("sample;level;concentration;unit;role\ns1;;{a};standard\ns2;;{b};standard\ns3;;{c};standard\nq;;{q};qc\n")
}

/// Standards in nM, nmol/L and \u{b5}mol/L are one series: the line, the concentrations and the accuracy of the QC are those of a table in one unit.
#[test]
fn standards_in_several_molar_units_make_one_line() {
    let plain = table(["500;nM", "1000;nM", "5000;nM", "2000;nM"]);
    let mixed = table(["500;nM", "1;\u{b5}mol/L", "5000;nM", "2;\u{3bc}M"]);
    let ((doc, csv, _), (one, want, _)) = (run(&[], AREAS, &mixed), run(&[], AREAS, &plain));
    assert_eq!(csv, want);
    assert_eq!(doc.get("curves"), one.get("curves"));
    let note = "1 \u{b5}mol/L -> 1000 nM";
    assert!(log_has(&doc, "applied", "unit_converted", note));
    let q: Vec<&str> = line(&csv, "A,q,").split(',').collect();
    close(q[9].parse().unwrap(), 100.0);
}

/// A mass and an amount never meet in one line, and a QC of the other kind has no accuracy: the molar mass is not known here.
#[test]
fn a_mass_and_an_amount_are_not_converted() {
    let s = table(["500;nM", "1;\u{b5}g/L", "5;\u{b5}M", "2;\u{b5}M"]);
    let err = curve_text(&p(&[]), AREAS.as_bytes(), s.as_bytes()).unwrap_err();
    assert_eq!(err.key, "err.flow.curve.unit");
    let s = table(["500;nM", "1;\u{b5}M", "5;\u{b5}M", "2;ppm"]);
    let (doc, csv, _) = run(&[], AREAS, &s);
    let note = "ppm -> \u{b5}M";
    assert!(log_has(
        &doc,
        "reported_in_curve_unit",
        "unit_differs",
        note
    ));
    assert_eq!(line(&csv, "A,q,").split(',').nth(9), Some(""));
}

/// A label the program does not know, or none, is kept and changes no number: another name for the same table gives the same line.
#[test]
fn another_label_never_rescales() {
    let line_of = |unit: &str| {
        let s = ["500", "1000", "5000", "2000"].map(|v| format!("{v};{unit}"));
        let (doc, _, _) = run(&[], AREAS, &table([&s[0], &s[1], &s[2], &s[3]]));
        let c = doc.get("curves").unwrap().at(0).unwrap();
        assert_eq!(c.get("unit").and_then(Value::str), Some(unit));
        (
            c.get("a").and_then(Value::f64),
            c.get("b").and_then(Value::f64),
        )
    };
    let want = line_of("nM");
    assert!(want.1.is_some());
    for unit in ["", "a.u.", "\u{b5}g/L", "mol/L"] {
        assert_eq!(line_of(unit), want, "{unit}");
    }
}
