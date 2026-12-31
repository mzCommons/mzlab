//! `quant.competition@1` on synthetic runs with known constants (every number invented).

use mzlab_core::json::{parse, Value};

use super::competition::competition_text;

const TIMES: [f64; 6] = [0., 1., 2., 4., 6., 8.];

/// Runs of `rate = 3 C / (C + K)`, K = 8 in the blank and 20 in the sample; `bend` = false makes the rate proportional to C.
fn runs(bend: bool) -> String {
    let mut out = String::from("run,matrix,concentration,time,area\n");
    for (matrix, k) in [("blank", 8.), ("sample", 20.)] {
        for c in [2., 5., 10., 20., 50.] {
            let decay = if bend { 3. / (c + k) } else { 0.1 };
            for t in TIMES {
                let area = 1000. * (-decay * t).exp();
                out.push_str(&format!("{matrix}-{c},{matrix},{c},{t},{area}\n"));
            }
        }
    }
    out
}

fn params(list: &[(&str, Value)]) -> Vec<(String, Value)> {
    list.iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect()
}

fn with_constant() -> Vec<(String, Value)> {
    params(&[
        ("probe_k", Value::Num(2.0e9)),
        ("probe_source", Value::Str("invented".into())),
    ])
}

fn doc(p: &[(String, Value)], runs: &str, areas: &str) -> (Value, Vec<String>) {
    let (json, warnings) = competition_text(p, runs.as_bytes(), areas.as_bytes()).unwrap();
    (parse(json.as_bytes()).unwrap(), warnings)
}

fn near(v: Option<&Value>, want: f64) -> bool {
    v.and_then(Value::f64)
        .is_some_and(|x| (x - want).abs() < want.abs() * 1e-3)
}

#[test]
fn the_report_gives_the_scavenging_rates_their_difference_and_the_equation() {
    let (d, warnings) = doc(&with_constant(), &runs(true), "");
    assert!(warnings.is_empty(), "{warnings:?}");
    // K in µM: 2e9 1/(M s) x 8e-6 M = 16000 1/s
    let m = d.get("matrices").unwrap().at(0).unwrap();
    assert!(near(m.get("k"), 8.) && near(m.get("scavenging"), 16000.));
    let diff = d.get("difference").unwrap();
    assert!(near(diff.get("difference"), 24000.));
    assert_eq!(
        d.get("units").unwrap().get("rate").and_then(Value::str),
        Some("uM/min")
    );
    assert!(d.get("equations").unwrap().get("matrix").is_some());
}

#[test]
fn a_straight_line_gives_the_slope_and_no_k() {
    let (d, warnings) = doc(&with_constant(), &runs(false), "");
    let m = d.get("matrices").unwrap().at(0).unwrap();
    assert_eq!(m.get("model").and_then(Value::str), Some("slope"));
    assert!(near(m.get("slope"), 0.1) && m.get("k").is_none());
    assert!(d.get("difference").unwrap().is_null());
    assert!(warnings.contains(&"warn.flow.competition.noK".to_string()));
}

#[test]
fn areas_of_another_table_are_joined_by_file() {
    let mut table = String::from("run,matrix,concentration,time,file\n");
    let mut areas = String::from("file,id,area\n");
    for (i, row) in runs(true).lines().skip(1).enumerate() {
        let c: Vec<&str> = row.split(',').collect();
        table.push_str(&format!("{},{},{},{},f{i}.mzML\n", c[0], c[1], c[2], c[3]));
        areas.push_str(&format!("f{i},probe,{}\nf{i},other,1\n", c[4]));
    }
    let mut p = with_constant();
    p.push(("ion".into(), Value::Str("probe".into())));
    let (joined, _) = doc(&p, &table, &areas);
    let (direct, _) = doc(&with_constant(), &runs(true), "");
    assert_eq!(joined.get("difference"), direct.get("difference"));
    let e = competition_text(&with_constant(), table.as_bytes(), areas.as_bytes()).unwrap_err();
    assert_eq!(e.key, "err.flow.competition.param");
}

#[test]
fn a_constant_needs_its_source_and_a_bad_row_names_its_line() {
    let p = params(&[("probe_k", Value::Num(1.0e9))]);
    let e = competition_text(&p, runs(true).as_bytes(), b"").unwrap_err();
    assert_eq!(e.key, "err.flow.competition.source");
    let e = competition_text(
        &[],
        b"run,matrix,concentration,time,area\nb,river,1,0,1\n",
        b"",
    )
    .unwrap_err();
    assert!(format!("{e:?}").contains("line 2: matrix"), "{e:?}");
}
