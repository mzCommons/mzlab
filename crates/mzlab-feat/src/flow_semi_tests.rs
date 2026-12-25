//! Tests of `quant.semi_estimate`: invented tables whose response factor follows a known line against the retention time.

use super::*;
use crate::aligned::{Aligned, CELL_ABSENT, CELL_DETECTED};
use crate::recipe::Recipe;
use crate::store::{write_table, Origin};
use mzlab_core::json::Value;

/// One file; row k at rt = 1 + k; the area of row k is `conc * exp(a + b * rt) * noise[k]`.
fn table(rows: &[(f64, Option<f64>)]) -> Vec<u8> {
    let mut t = Aligned::with_capacity(1, rows.len());
    for (k, (rt, area)) in rows.iter().enumerate() {
        t.mz.push(200.0 + k as f64);
        t.rt.push(*rt);
        t.area.push(area.unwrap_or(0.0));
        t.height.push(1e5);
        t.apex_rt.push(*rt as f32);
        t.width.push(0.1);
        t.state.push(if area.is_some() {
            CELL_DETECTED
        } else {
            CELL_ABSENT
        });
    }
    write_table(&t, &Recipe::default(), &Origin::default())
}

/// Area of a compound of concentration `c` at `rt` with the invented factor `exp(10 + 0.2 rt) * wobble`.
fn area(c: f64, rt: f64, wobble: f64) -> f64 {
    c * libm::exp(10.0 + 0.2 * rt) * wobble
}

fn rows(wobble: &[f64]) -> Vec<(f64, Option<f64>)> {
    // rows 1..=6 are standards (conc 10), rows 7 and 8 unknowns of conc 50 (inside) and 50 (outside the range)
    let mut v: Vec<(f64, Option<f64>)> = (0..6)
        .map(|k| {
            let rt = 1.0 + k as f64;
            (rt, Some(area(10.0, rt, wobble[k])))
        })
        .collect();
    v.push((3.5, Some(area(50.0, 3.5, 1.0))));
    v.push((9.0, Some(area(50.0, 9.0, 1.0))));
    v.push((4.0, None));
    v
}

const STDS: &str = "id,conc\n1,10\n2,10\n3,10\n4,10\n5,10\n6,10\n";

fn field<'a>(csv: &'a str, id: u32, col: &str) -> &'a str {
    let mut lines = csv.lines();
    let head: Vec<&str> = lines.next().unwrap().split(',').collect();
    let k = head.iter().position(|h| *h == col).unwrap();
    lines
        .find(|l| l.split(',').next() == Some(&id.to_string()))
        .unwrap()
        .split(',')
        .nth(k)
        .unwrap()
}

#[test]
fn a_noise_free_line_gives_the_true_concentration() {
    let m = estimate(&table(&rows(&[1.0; 6])), STDS.as_bytes(), "").unwrap();
    let est: f64 = field(&m.csv, 7, "conc_estimate").parse().unwrap();
    assert!((est - 50.0).abs() < 1e-3, "{est}");
    assert_eq!(field(&m.csv, 7, "conc_estimate_model"), "rt-line");
    assert_eq!(field(&m.csv, 7, "conc_estimate_domain"), "inside");
    assert_eq!(field(&m.csv, 8, "conc_estimate_domain"), "outside");
    // a standard keeps no estimate, a row with no peak neither
    assert_eq!(field(&m.csv, 1, "conc_estimate"), "");
    assert_eq!(field(&m.csv, 1, "conc_estimate_model"), "standard");
    assert_eq!(field(&m.csv, 9, "conc_estimate"), "");
    assert!(m.warnings.contains(&WARN_NO_AREA));
    assert!(!m.warnings.contains(&WARN_FEW));
}

/// With 5 standards the estimates come from a line, so the check holds each one out of a line too: on a noise-free line it finds no error.
#[test]
fn the_check_of_five_standards_uses_the_line_of_the_estimates() {
    let s = "id,conc\n1,10\n2,10\n3,10\n4,10\n5,10\n";
    let m = estimate(&table(&rows(&[1.0; 6])), s.as_bytes(), "").unwrap();
    let v = json::parse(m.model.as_bytes()).unwrap();
    assert_eq!(v.get("model").and_then(Value::str), Some("rt-line"));
    let loo = v.get("leave_one_out").unwrap();
    let fold = loo.get("median_fold_error").and_then(Value::f64).unwrap();
    assert!((fold - 1.0).abs() < 1e-9, "{fold}");
}

#[test]
fn few_standards_use_the_median_and_a_wide_interval() {
    let w = [1.0, 1.3, 0.8, 1.0, 1.0, 1.0];
    let s = "id,conc\n1,10\n2,10\n3,10\n";
    let m = estimate(&table(&rows(&w)), s.as_bytes(), "").unwrap();
    assert_eq!(field(&m.csv, 7, "conc_estimate_model"), "median");
    assert!(m.warnings.contains(&WARN_FEW));
    let (lo, hi): (f64, f64) = (
        field(&m.csv, 7, "conc_estimate_low").parse().unwrap(),
        field(&m.csv, 7, "conc_estimate_high").parse().unwrap(),
    );
    let est: f64 = field(&m.csv, 7, "conc_estimate").parse().unwrap();
    assert!(lo < est && est < hi);
    let f: f64 = field(&m.csv, 7, "conc_estimate_factor").parse().unwrap();
    assert!((hi / est - f).abs() < 1e-5 * f && (est / lo - f).abs() < 1e-5 * f);
}

#[test]
fn noisy_standards_give_an_interval_that_covers_most_held_out_standards() {
    // 12 standards with a fixed wobble of about 20 %; validation numbers of the model text
    let w = [
        1.0, 1.2, 0.85, 1.1, 0.9, 1.25, 0.8, 1.05, 0.95, 1.15, 0.88, 1.08,
    ];
    let r: Vec<(f64, Option<f64>)> = w
        .iter()
        .enumerate()
        .map(|(k, x)| {
            let rt = 1.0 + k as f64 * 0.7;
            (rt, Some(area(10.0, rt, *x)))
        })
        .collect();
    let s: String = std::iter::once("id,conc\n".to_string())
        .chain((1..=12).map(|i| format!("{i},10\n")))
        .collect();
    let m = estimate(&table(&r), s.as_bytes(), "{\"unit\":\"ug/L\"}").unwrap();
    let v = json::parse(m.model.as_bytes()).unwrap();
    let loo = v.get("leave_one_out").unwrap();
    let cov = loo.get("coverage").and_then(Value::f64).unwrap();
    let fold = loo.get("median_fold_error").and_then(Value::f64).unwrap();
    assert!(cov >= 0.75, "coverage {cov}");
    assert!(fold < 1.3, "fold {fold}");
    assert!(m.csv.lines().nth(1).unwrap().ends_with(",ug/L"));
}

/// The CSV of a spreadsheet in Italian or German: `;` between the cells and a decimal comma.
#[test]
fn a_semicolon_list_with_a_decimal_comma_reads_like_the_plain_one() {
    let t = table(&rows(&[1.0; 6]));
    let list = |d: &str, c: &str| {
        let r: String = (1..=6)
            .map(|k| format!("\"X{d} {k}\"{d}{k}{d}2{c}5\n"))
            .collect();
        estimate(&t, format!("name{d}id{d}conc\n{r}").as_bytes(), "").unwrap()
    };
    let plain = list(",", ".");
    assert_eq!(list(";", ",").csv, plain.csv);
    assert_eq!(list("\t", ",").csv, plain.csv);
}

#[test]
fn bad_inputs_are_refused() {
    let t = table(&rows(&[1.0; 6]));
    for s in [
        "id,conc\n1,10\n",
        "id,conc\n1,0\n2,3\n",
        "name,x\na,1\n",
        "id,conc\nx,1\n2,3\n",
        "",
    ] {
        let e = estimate(&t, s.as_bytes(), "").err().unwrap();
        assert_eq!(e.key, ERR_STANDARDS, "{s}");
    }
    for p in ["{\"unit\":3}", "{\"unit\":\"a,b\"}", "nope"] {
        assert_eq!(
            estimate(&t, STDS.as_bytes(), p).err().unwrap().key,
            ERR_PARAMS
        );
    }
    // an unknown id is left out with a warning, the others still count
    let m = estimate(&t, "id,conc\n1,10\n2,10\n99,5\n".as_bytes(), "").unwrap();
    assert!(m.warnings.contains(&WARN_LEFT_OUT));
}

#[test]
fn unit_limit_counts_characters_and_preserves_the_label() {
    let t = table(&rows(&[1.0; 6]));
    for unit in ["abcdefghijklmnop", "abcdefghijklmµ/L", "µg/L"] {
        let params = format!(r#"{{"unit":"{unit}"}}"#);
        let m = estimate(&t, STDS.as_bytes(), &params).unwrap();
        assert!(m
            .csv
            .lines()
            .skip(1)
            .all(|line| line.rsplit(',').next() == Some(unit)));
        let model = json::parse(m.model.as_bytes()).unwrap();
        assert_eq!(model.get("unit").and_then(Value::str), Some(unit));
    }
    for unit in [
        "abcdefghijklmnopq",
        "abcdefghijklmnµ/L",
        "",
        "a,b",
        "a\\\"b",
        "a\\nb",
        "a\\rb",
    ] {
        let params = format!(r#"{{"unit":"{unit}"}}"#);
        assert_eq!(unit_of(&params).unwrap_err().key, ERR_PARAMS);
    }
}

#[test]
fn the_json_of_the_page_is_the_native_result() {
    let t = table(&rows(&[1.0; 6]));
    let m = estimate(&t, STDS.as_bytes(), "").unwrap();
    let j = estimate_json(&t, STDS.as_bytes(), "").unwrap();
    let v = json::parse(j.as_bytes()).unwrap();
    assert_eq!(v.get("csv").and_then(Value::str), Some(m.csv.as_str()));
    assert_eq!(v.get("model").and_then(Value::str), Some(m.model.as_str()));
}

#[test]
fn a_quoted_name_with_a_comma_does_not_shift_the_columns() {
    let t = table(&rows(&[1.0; 6]));
    let s = "name,id,conc\n\"A,9\",1,10\n\"B,8\",2,10\n\"C\",3,10\n";
    let m = estimate(&t, s.as_bytes(), "").unwrap();
    assert_eq!(field(&m.csv, 1, "conc_estimate_model"), "standard");
    assert_eq!(field(&m.csv, 3, "conc_estimate_model"), "standard");
    assert_eq!(field(&m.csv, 4, "conc_estimate_model"), "median");
}

#[test]
fn extreme_values_stay_finite_in_log_space() {
    // an unknown far out on the line: exp(720) would overflow, the log-space value does not
    let r: Vec<(f64, Option<f64>)> = (0..5)
        .map(|k| {
            (
                1.0 + k as f64,
                Some(10.0 * libm::exp(10.0 + 2.0 * (1.0 + k as f64))),
            )
        })
        .chain([(355.0, Some(1e10))])
        .collect();
    let m = estimate(
        &table(&r),
        "id,conc\n1,10\n2,10\n3,10\n4,10\n5,10\n".as_bytes(),
        "",
    )
    .unwrap();
    let est: f64 = field(&m.csv, 6, "conc_estimate").parse().unwrap();
    assert!(est > 0.0 && est < 1e-300, "{est}");
}

#[test]
fn the_quantile_follows_student_beyond_the_table() {
    // scipy.stats.t.ppf(0.95, df)
    for (df, want) in [
        (30, 1.697261),
        (31, 1.695519),
        (40, 1.683851),
        (200, 1.652508),
    ] {
        assert!((t90(df) - want).abs() < 1e-4, "{df}: {}", t90(df));
    }
}

#[test]
fn a_standards_file_saved_by_a_spreadsheet_is_read() {
    let t = table(&rows(&[1.0, 1.1, 0.9, 1.05, 0.95, 1.0]));
    let plain = estimate(&t, STDS.as_bytes(), "").unwrap();
    let bom = estimate(&t, format!("\u{feff}{STDS}").as_bytes(), "").unwrap();
    assert_eq!(plain.csv, bom.csv);
    let semi = STDS.replace(',', ";").replace('.', ",");
    let sep = estimate(&t, format!("sep=;\r\n{semi};;\n").as_bytes(), "").unwrap();
    assert_eq!(plain.csv, sep.csv);
}
