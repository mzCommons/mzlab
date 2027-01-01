//! Saturation, interference and ion ratios along the calibration line, on invented responses with a known truth: what mzLab says, what it cannot see,
//! and that no sign changes a concentration.

use super::tests::{line, run};
use mzlab_core::json::Value;

const LEVELS: [f64; 8] = [1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0];
const HEAD: &str =
    "sample,channel,area,ion_ratio,ion_ratio_ref,ion_ratio_tol,ion_ratio_eu,ion_ratio_40\n";
const QUANT: &str = "300>100";
const QUAL: &str = "300>200";

fn check<'a>(doc: &'a Value, curve: usize, key: &str) -> &'a Value {
    let c = &doc.get("curves").unwrap().arr()[curve];
    c.get("checks").unwrap().get(key).unwrap()
}

fn num(v: &Value, key: &str) -> f64 {
    v.get(key).and_then(Value::f64).unwrap_or(f64::NAN)
}

fn amount(csv: &str, start: &str) -> f64 {
    line(csv, start).split(',').nth(7).unwrap().parse().unwrap()
}

fn logged(doc: &Value, reason: &str) -> Vec<(String, String)> {
    let text = |l: &Value, k: &str| l.get(k).and_then(Value::str).unwrap().to_string();
    let log = doc.get("log").unwrap().arr().iter();
    log.filter(|l| l.get("reason").and_then(Value::str) == Some(reason))
        .map(|l| (text(l, "analyte"), text(l, "sample")))
        .collect()
}

/// A detector that answers 100 for each unit up to near `ceiling`, then flattens.
fn detector(x: f64, ceiling: f64) -> f64 {
    let y = 100.0 * x;
    y / (1.0 + (y / ceiling).powi(4)).powf(0.25)
}

/// The standards of one analyte `A`, each with the answer of `f`, and one sample for each of `more`.
fn series(f: impl Fn(f64) -> f64, more: &[(&str, &str, f64)]) -> (String, String) {
    let mut r = String::from("sample,name,area\n");
    let mut s = String::from("sample,concentration,role\n");
    for x in LEVELS {
        r += &format!("s{x},A,{}\n", f(x));
        s += &format!("s{x},{x},standard\n");
    }
    for (name, role, y) in more {
        r += &format!("{name},A,{y}\n");
        s += &format!("{name},,{role}\n");
    }
    (r, s)
}

#[test]
fn a_flattened_highest_standard_is_said_and_leaving_it_out_gives_the_right_line() {
    let f = |x| detector(x, 15_000.0);
    let (r, s) = series(
        f,
        &[("mid", "sample", f(20.0)), ("top", "sample", f(180.0))],
    );
    for weight in ["1", "1/x", "1/x2", "1/y", "1/y2"] {
        let (doc, csv, warn) = run(&[("weight", weight)], &r, &s);
        assert!(warn.contains(&"warn.flow.curve.highest".into()), "{weight}");
        let high = check(&doc, 0, "highest");
        assert_eq!(num(high, "x"), 200.0);
        let pct = num(high, "pct");
        assert!((60.0..80.0).contains(&pct), "{weight}: {pct}");
        assert_eq!(logged(&doc, "highest_standard_low").len(), 1);
        // the standard stays: only the user takes it out
        assert!(line(&csv, "A,s200,").contains(",ok,"));
    }
    let (doc, csv, warn) = run(&[("exclude", "A|s200|the detector is saturated")], &r, &s);
    assert_eq!(warn, ["warn.flow.curve.excluded", "warn.flow.curve.range"]);
    assert_eq!(num(check(&doc, 0, "highest"), "x"), 100.0);
    assert!((amount(&csv, "A,mid,") - 20.0).abs() < 0.5);
    // a sample as strong as the standard left out: over the range, so its low amount is not taken for a good one
    assert!(line(&csv, "A,top,").contains(",above_range,"));
}

#[test]
fn a_ceiling_reached_by_several_standards_is_said_too() {
    // 50, 100 and 200 all answer the same
    let (r, s) = series(|x| (100.0 * x).min(5_000.0), &[]);
    for weight in ["1", "1/x", "1/x2"] {
        let (doc, _, warn) = run(&[("weight", weight)], &r, &s);
        // the flat top bends the line away from the lowest standard, except with 1/x² which follows it
        let mut want = vec!["warn.flow.curve.highest"];
        want.extend((weight != "1/x2").then_some("warn.flow.curve.limits"));
        assert_eq!(warn, want, "{weight}");
        assert!(num(check(&doc, 0, "highest"), "pct") < 85.0);
    }
}

#[test]
fn a_straight_or_quadratic_line_and_few_levels_say_nothing() {
    // ±6 % around the line, on a background that is large beside the low standards
    let k = std::cell::Cell::new(0);
    let noisy = |x: f64| {
        k.set(k.get() + 1);
        500.0 + 100.0 * x * [1.06, 0.94, 0.97, 1.05][k.get() % 4]
    };
    let (r, s) = series(noisy, &[]);
    let (doc, _, warn) = run(&[], &r, &s);
    assert!(warn.is_empty(), "{warn:?}");
    let pct = num(check(&doc, 0, "highest"), "pct");
    assert!((90.0..110.0).contains(&pct), "{pct}");
    // the quadratic follows the bend: no straight line to compare with
    let (r, s) = series(|x| detector(x, 15_000.0), &[]);
    let (doc, ..) = run(&[("model", "quadratic")], &r, &s);
    assert!(matches!(check(&doc, 0, "highest"), Value::Null));
    let three = |t: &str| {
        let far = ["s5,", "s10,", "s20,", "s50,", "s100,"];
        let kept = t.lines().filter(|l| !far.iter().any(|p| l.starts_with(p)));
        kept.map(|l| format!("{l}\n")).collect::<String>()
    };
    let (doc, ..) = run(&[], &three(&r), &three(&s));
    assert!(matches!(check(&doc, 0, "highest"), Value::Null));
}

#[test]
fn a_compound_that_adds_to_every_file_shows_in_the_blank() {
    // 40 counts in every file, against 140 of the lowest standard
    let f = |x| 40.0 + 100.0 * x;
    let (r, s) = series(f, &[("b", "blank", 40.0), ("u", "sample", f(10.0))]);
    let (doc, csv, warn) = run(&[], &r, &s);
    assert_eq!(warn, ["warn.flow.curve.blank", "warn.flow.curve.limits"]);
    assert_eq!(logged(&doc, "blank_high"), [("A".into(), "b".into())]);
    // the same in every file: the intercept takes it away
    assert!((amount(&csv, "A,u,") - 10.0).abs() < 1e-6);
    let (_, _, warn) = run(&[("exclude", "A|b|wrong vial")], &r, &s);
    assert!(!warn.contains(&"warn.flow.curve.blank".into()), "{warn:?}");
    let (r, s) = series(|x| 100.0 * x, &[("b", "blank", 20.0)]);
    let (_, _, warn) = run(&[], &r, &s);
    // only the limits of an exact line
    assert_eq!(warn, ["warn.flow.curve.limits"], "20 % is accepted");
}

#[test]
fn a_compound_under_the_internal_standard_of_one_file_is_the_highest_one() {
    let (mut r, s) = series(|x| 100.0 * x, &[("u", "sample", 1000.0)]);
    for x in LEVELS {
        r += &format!("s{x},IS,1000\n");
    }
    r += "u,IS,1600\n";
    let (doc, csv, _) = run(&[("istd", "IS")], &r, &s);
    let high = check(&doc, 0, "istd").get("highest").unwrap();
    assert_eq!(high.get("sample").and_then(Value::str), Some("u"));
    assert!((num(high, "pct") - 160.0).abs() < 1e-9);
    assert!((amount(&csv, "A,u,") - 6.25).abs() < 1e-6);
}

/// Two transitions as the table of integrations writes them: (sample, role, amount, quantifier, qualifier or no peak). The reference ratio is 0.5.
fn transitions(rows: &[(String, &str, f64, f64, Option<f64>)]) -> (String, String) {
    let mut r = String::from(HEAD);
    let mut s = String::from("sample,concentration,role\n");
    for (name, role, x, quant, qual) in rows {
        r += &format!("{name},{QUANT},{quant},,,,,\n");
        r += &match qual {
            Some(v) => {
                let off = (v / quant - 0.5).abs() / 0.5;
                let word = |t: f64| if off <= t { "pass" } else { "fail" };
                let (eu, fixed) = (word(0.25), word(0.4));
                format!("{name},{QUAL},{v},{},0.5,0.25,{eu},{fixed}\n", v / quant)
            }
            None => format!("{name},{QUAL},,,,,,\n"),
        };
        let x = if *x > 0.0 {
            format!("{x}")
        } else {
            String::new()
        };
        s += &format!("{name},{x},{role}\n");
    }
    (r, s)
}

fn standards(ceiling: f64) -> Vec<(String, &'static str, f64, f64, Option<f64>)> {
    let row = |x: f64| {
        let quant = detector(x, ceiling);
        (format!("s{x}"), "standard", x, quant, Some(50.0 * x))
    };
    LEVELS.into_iter().map(row).collect()
}

#[test]
fn the_ratio_finds_a_compound_under_the_quantifier_of_one_sample() {
    let mut rows = standards(1e12);
    rows.push(("clean".into(), "sample", 0.0, 1000.0, Some(500.0)));
    rows.push(("dirty".into(), "sample", 0.0, 2000.0, Some(500.0)));
    rows.push(("alone".into(), "sample", 0.0, 1000.0, None));
    // under the lowest standard nothing is quantified, so its ratio is not counted
    rows.push(("trace".into(), "sample", 0.0, 20.0, Some(40.0)));
    let (r, s) = transitions(&rows);
    let (doc, csv, warn) = run(&[], &r, &s);
    assert!(
        warn.contains(&"warn.flow.curve.ionRatio".into()),
        "{warn:?}"
    );
    let t = check(&doc, 0, "ion_ratio");
    assert_eq!((num(t, "n"), num(t, "checked")), (11.0, 10.0));
    assert_eq!((num(t, "fail_eu"), num(t, "fail_40")), (1.0, 1.0));
    let both = [
        (QUANT.into(), "dirty".into()),
        (QUAL.into(), "dirty".into()),
    ];
    assert_eq!(logged(&doc, "ion_ratio_failed"), both);
    // the amount stays as it is
    assert!((amount(&csv, &format!("{QUANT},dirty,")) - 20.0).abs() < 1e-6);
    let alone = line(&csv, &format!("{QUANT},alone,"));
    assert!(alone.ends_with(",not checked,not checked"), "{alone}");
}

#[test]
fn the_ratio_finds_a_sample_that_saturates_only_the_quantifier() {
    // the quantifier stops at 5000: the standards from 50 on, and a sample of 150 that reads far lower
    let mut rows = standards(5_000.0);
    let x = 150.0;
    rows.push((
        "u".into(),
        "sample",
        0.0,
        detector(x, 5_000.0),
        Some(50.0 * x),
    ));
    let (r, s) = transitions(&rows);
    let out = format!("{QUANT}|s100|saturated;{QUANT}|s200|saturated");
    let (doc, csv, warn) = run(&[("exclude", &out)], &r, &s);
    assert!(
        warn.contains(&"warn.flow.curve.ionRatio".into()),
        "{warn:?}"
    );
    assert!(amount(&csv, &format!("{QUANT},u,")) < 75.0);
    let hits = logged(&doc, "ion_ratio_failed");
    assert!(hits.contains(&(QUANT.into(), "u".into())), "{hits:?}");
    // the standards left out are not behind any amount
    assert!(!hits.contains(&(QUANT.into(), "s200".into())), "{hits:?}");
}

#[test]
fn a_qualifier_without_a_peak_does_not_hide_the_other_one() {
    let mut r = String::from(HEAD);
    let mut s = String::from("sample,concentration,role\n");
    for x in [1.0, 2.0, 5.0] {
        r += &format!("s{x},{QUANT},{},,,,,\n", 100.0 * x);
        r += &format!("s{x},{QUAL},{},0.5,0.5,0.25,pass,pass\n", 50.0 * x);
        r += &format!("s{x},300>250,{},0.2,0.2,0.3,pass,pass\n", 20.0 * x);
        s += &format!("s{x},{x},standard\n");
    }
    r += &format!("u,{QUANT},300,,,,,\nu,{QUAL},30,0.1,0.5,0.25,fail,fail\nu,300>250,,,,,,\n");
    s += "u,,sample\n";
    let (doc, csv, _) = run(&[], &r, &s);
    assert!(line(&csv, &format!("{QUANT},u,")).ends_with(",fail,fail"));
    assert_eq!(num(check(&doc, 0, "ion_ratio"), "fail_40"), 1.0);
}

/// Two isomers share the precursor, each with its own qualifier. `twice`: Alphazine has two integrated peaks in the sample.
fn isomers(twice: bool) -> (String, String) {
    let mut r = String::from(
        "sample,channel,label,start_min,end_min,area,ion_ratio,ion_ratio_ref,ion_ratio_tol,ion_ratio_eu,ion_ratio_40\n",
    );
    let mut s = String::from("sample,concentration,role\n");
    for (f, x) in [("s1", 1), ("s2", 2), ("s3", 3), ("u", 2)] {
        let alpha = if f == "u" {
            "0.1,0.5,0.25,fail,fail"
        } else {
            "0.5,0.5,0.25,pass,pass"
        };
        r += &format!("{f},{QUANT},Alphazine quant,1,2,{},,,,,\n", 100 * x);
        if twice && f == "u" {
            r += &format!("{f},{QUANT},Alphazine quant,2,3,70,,,,,\n");
        }
        r += &format!("{f},{QUAL},Alphazine qual,1,2,{},{alpha}\n", 50 * x);
        r += &format!("{f},300>150,Betazine quant,4,5,{},,,,,\n", 100 * x);
        r += &format!(
            "{f},300>250,Betazine qual,4,5,{},0.4,0.4,0.25,pass,pass\n",
            40 * x
        );
        s += &format!(
            "{f},{},{}\n",
            if f == "u" {
                String::new()
            } else {
                x.to_string()
            },
            if f == "u" { "sample" } else { "standard" }
        );
    }
    (r, s)
}

#[test]
fn each_isomer_keeps_the_ratio_of_its_own_qualifier() {
    let (r, s) = isomers(false);
    let (_, csv, warn) = run(&[], &r, &s);
    assert!(line(&csv, "Alphazine quant,u,").ends_with(",fail,fail"));
    assert!(line(&csv, "Betazine quant,u,").ends_with(",pass,pass"));
    assert_eq!(warn, ["warn.flow.curve.ionRatio", "warn.flow.curve.limits"]);
    // two peaks of Alphazine: it has no amount, and its ratio does not move to the isomer
    let (r, s) = isomers(true);
    let (_, csv, _) = run(&[], &r, &s);
    assert!(line(&csv, "Betazine quant,u,").ends_with(",pass,pass"));
}

#[test]
fn with_a_line_for_each_batch_the_ratios_are_those_of_the_batch() {
    let mut r = String::from(HEAD);
    let mut s = String::from("sample,concentration,role,batch\n");
    for b in ["one", "two"] {
        for x in [1.0, 2.0, 4.0] {
            let ok = b == "one" || x < 4.0;
            let (v, w) = if ok { (0.5, "pass") } else { (0.1, "fail") };
            r += &format!("{b}{x},{QUANT},{},,,,,\n", 100.0 * x);
            r += &format!("{b}{x},{QUAL},{},{v},0.5,0.25,{w},{w}\n", 100.0 * x * v);
            s += &format!("{b}{x},{x},standard,{b}\n");
        }
    }
    let (doc, ..) = run(&[("batches", "separate")], &r, &s);
    for (k, fails) in [(0, 0.0), (1, 1.0)] {
        let t = check(&doc, k, "ion_ratio");
        assert_eq!((num(t, "n"), num(t, "fail_40")), (3.0, fails));
        let list = doc.get("curves").unwrap().arr()[k].get("ion_ratios");
        assert_eq!(list.unwrap().arr().len(), 3);
    }
}
