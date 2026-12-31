//! The text of `table.covariate@1` against independent programs, on an invented CSV table and samples file.
//!
//! The expected numbers were computed once outside mzLab: `scipy.stats.spearmanr` and `scipy.stats.kruskal` 1.18 (effect = H / (n - 1)),
//! the exact permutation p by listing all 8! orders with numpy, and for the variable measured inside each reactor `pingouin.rm_corr`
//! 0.7 (repeated-measures correlation) on the ranks inside each reactor, with a permutation p of 200 000 shuffles inside the reactors.
//! The engine's p comes from 10 000 orders, so it is compared within its sampling error.

use mzlab_core::json::{parse, Value};

use crate::flow_covariate::{covariate_csv, covariate_text};

const PH: [f64; 8] = [3., 4., 4., 5., 6., 7., 8., 9.];
// signals of reactor 1..8 at 0 and 10 min
const AT: [[(u32, u32); 8]; 3] = [
    [
        (12, 14),
        (15, 19),
        (22, 18),
        (21, 27),
        (35, 29),
        (33, 41),
        (52, 44),
        (47, 61),
    ],
    [
        (90, 80),
        (84, 70),
        (60, 66),
        (72, 74),
        (41, 49),
        (55, 45),
        (30, 32),
        (38, 20),
    ],
    [
        (10, 12),
        (40, 44),
        (13, 15),
        (9, 7),
        (33, 31),
        (12, 10),
        (30, 34),
        (8, 12),
    ],
];
const RHO: [f64; 3] = [0.9940297973880049, -0.934148484292342, -0.16970008634792816];
const P: [f64; 3] = [
    9.92063492063492e-05,
    0.0016865079365079366,
    0.6886904761904762,
];
const EFFECT: [f64; 3] = [
    0.7619047619047612,
    0.7619047619047612,
    0.0030487804878047047,
];
const P_LAMP: [f64; 3] = [0.02857142857142857, 0.02857142857142857, 1.0];

// four reactors at five times, a measured pH that goes up and down
const PATH_PH: [[f64; 5]; 4] = [
    [5.0, 6.2, 4.1, 5.6, 4.6],
    [6.5, 5.1, 7.2, 5.9, 6.8],
    [4.2, 5.4, 4.8, 3.9, 5.0],
    [7.0, 6.1, 6.6, 7.4, 5.8],
];
const PATH: [[[u32; 5]; 4]; 3] = [
    [
        [30, 41, 22, 35, 28],
        [52, 40, 60, 47, 55],
        [18, 29, 20, 15, 27],
        [80, 66, 70, 85, 61],
    ],
    [
        [50, 31, 55, 40, 58],
        [33, 41, 30, 39, 28],
        [70, 52, 57, 77, 60],
        [20, 34, 29, 18, 31],
    ],
    [
        [11, 14, 13, 19, 12],
        [21, 17, 22, 18, 25],
        [31, 36, 33, 30, 38],
        [41, 47, 40, 45, 43],
    ],
];
const PATH_RHO: [f64; 3] = [1.0, -0.9, 0.55];
const PATH_TIME: f64 = -0.07499999999999982;
const PATH_P: [f64; 3] = [0.0, 5e-06, 0.02776];
const PATH_INTERVAL: [[f64; 2]; 2] = [
    [-0.9728468028046843, -0.6649135447303285],
    [0.011305914190493855, 0.8412563036516771],
];

/// `files`: name and the members of its row after the common ones; `areas`: one list per feature, one area per file.
fn run(files: &[(String, String)], areas: &[Vec<u32>], params: &[(&str, &str)]) -> (Value, String) {
    let head: Vec<String> = files
        .iter()
        .map(|f| format!("datafile:{}:area", f.0))
        .collect();
    let mut table = format!("id,mz,rt,{}\n", head.join(","));
    for (k, row) in areas.iter().enumerate() {
        let cells: Vec<String> = row.iter().map(u32::to_string).collect();
        table += &format!("{},{},{},{}\n", k + 1, 101 + k, k + 1, cells.join(","));
    }
    let rows: Vec<String> = files
        .iter()
        .enumerate()
        .map(|(k, (file, more))| {
            format!("{{\"file\":\"{file}\",\"sha256\":\"\",\"injection_order\":{},\"series\":\"\",\"kind\":\"sample\",\"time_unit\":\"min\",\"time_confirmed\":true,\"replicate\":1,\"istd\":false,\"note\":\"\",\"compound\":\"\",{more}}}", k + 1)
        })
        .collect();
    let samples = format!(
        "{{\"schema\":\"samples/1\",\"columns\":[],\"samples\":[{}]}}",
        rows.join(",")
    );
    let params: Vec<(String, Value)> = params
        .iter()
        .map(|(k, v)| (k.to_string(), Value::Str(v.to_string())))
        .collect();
    let report =
        covariate_text(&params, "table.csv", table.as_bytes(), samples.as_bytes()).unwrap();
    let sheet = covariate_csv(&report).unwrap();
    (parse(report.as_bytes()).unwrap(), sheet)
}

/// The strata of the feature `id`.
fn strata(report: &Value, id: usize) -> Vec<Value> {
    let rows = report.get("rows").unwrap().arr();
    let row = rows
        .iter()
        .find(|r| r.get("id").and_then(Value::str) == Some(&id.to_string()))
        .unwrap();
    row.get("strata").unwrap().arr().to_vec()
}

fn number(v: &Value, key: &str) -> f64 {
    v.get(key)
        .and_then(Value::f64)
        .unwrap_or_else(|| panic!("{key}"))
}

fn near_p(got: f64, exact: f64) -> bool {
    (got - exact).abs() <= 4.0 * libm::sqrt(exact * (1.0 - exact) / 10000.0) + 2e-4
}

/// Eight reactors at 0 and 10 minutes.
fn reactors(more: impl Fn(usize) -> String) -> Vec<(String, String)> {
    (0..8)
        .flat_map(|k| [0, 10].map(|t| (k, t)))
        .map(|(k, t)| {
            let lamp = if k < 4 { "led" } else { "uv" };
            let row = format!("\"reactor_id\":\"r{k}\",\"time\":{t},\"extra\":{{\"pH\":{},\"lamp\":\"{lamp}\"}}{}", PH[k], more(k));
            (format!("r{k}_{t}.mzML"), row)
        })
        .collect()
}

fn signals() -> Vec<Vec<u32>> {
    AT.iter()
        .map(|f| f.iter().flat_map(|p| [p.0, p.1]).collect())
        .collect()
}

#[test]
fn a_number_and_a_category_match_the_reference() {
    let files = reactors(|_| String::new());
    let (report, _) = run(&files, &signals(), &[("variable", "pH")]);
    assert!(report.get("design").is_none());
    for f in 0..3 {
        let s = &strata(&report, f + 1)[0];
        assert_eq!(number(s, "n_units"), 8.0);
        assert!((number(s, "rho") - RHO[f]).abs() < 1e-12);
        assert!(near_p(number(s, "p"), P[f]), "{f}: {}", number(s, "p"));
    }
    let (report, _) = run(&files, &signals(), &[("variable", "lamp")]);
    for f in 0..3 {
        let s = &strata(&report, f + 1)[0];
        assert!((number(s, "effect") - EFFECT[f]).abs() < 1e-12);
        assert!(near_p(number(s, "p"), P_LAMP[f]), "{f}: {}", number(s, "p"));
    }
}

#[test]
fn a_variable_measured_inside_each_reactor_matches_the_reference() {
    let files: Vec<(String, String)> = (0..4)
        .flat_map(|u| (0..5).map(move |t| (u, t)))
        .map(|(u, t)| {
            let row = format!(
                "\"reactor_id\":\"r{u}\",\"time\":{},\"extra\":{{\"pH\":{}}}",
                5 * t,
                PATH_PH[u][t]
            );
            (format!("r{u}_{t}.mzML"), row)
        })
        .collect();
    let areas: Vec<Vec<u32>> = PATH.iter().map(|f| f.concat()).collect();
    let (report, sheet) = run(&files, &areas, &[("variable", "pH")]);
    assert_eq!(report.get("design").and_then(Value::str), Some("within"));
    for f in 0..3 {
        let s = &strata(&report, f + 1)[0];
        assert_eq!(
            (number(s, "n_units"), number(s, "n_observations")),
            (4.0, 20.0)
        );
        assert!((number(s, "rho") - PATH_RHO[f]).abs() < 1e-12);
        assert!((number(s, "variable_time_rho") - PATH_TIME).abs() < 1e-12);
        assert!(near_p(number(s, "p"), PATH_P[f]), "{f}: {}", number(s, "p"));
        if f > 0 {
            let got = s.get("interval").unwrap().arr();
            for (got, want) in got.iter().zip(PATH_INTERVAL[f - 1]) {
                assert!((got.f64().unwrap() - want).abs() < 1e-9);
            }
        }
    }
    let lines: Vec<&str> = sheet.lines().collect();
    assert_eq!(lines[0], "id,mz,rt_min,stratum,unit,variable_value,response,time_min,n_units,missing,descriptive,rho,p,q,n_observations,variable_time_rho");
    assert_eq!(lines.len(), 1 + 3 * 20);
}

#[test]
fn polarities_and_methods_are_never_mixed_by_mistake() {
    // the same eight reactors measured in both polarities: the first signal in positive, the second in negative
    let mut files = Vec::new();
    for (name, sign) in [("pos", 1), ("neg", -1)] {
        for (file, row) in reactors(|_| format!(",\"polarity\":{sign}")) {
            files.push((format!("{name}_{file}"), row));
        }
    }
    let both = vec![[signals()[0].clone(), signals()[1].clone()].concat()];
    let (report, _) = run(&files, &both, &[("variable", "pH")]);
    let found: Vec<(String, f64, f64)> = strata(&report, 1)
        .iter()
        .map(|s| {
            (
                s.get("stratum").unwrap().str().unwrap().to_string(),
                number(s, "n_units"),
                number(s, "rho"),
            )
        })
        .collect();
    assert_eq!(found.len(), 2);
    assert_eq!((found[0].0.as_str(), found[0].1), ("||negative", 8.0));
    assert!((found[0].2 - RHO[1]).abs() < 1e-12);
    assert_eq!((found[1].0.as_str(), found[1].1), ("||positive", 8.0));
    assert!((found[1].2 - RHO[0]).abs() < 1e-12);
    let said = |report: &Value, key: &str| {
        let choices = report.get("choices").unwrap().arr();
        let found = choices
            .iter()
            .find(|c| c.get("key").and_then(Value::str) == Some(key));
        found.map(|c| c.get("value").unwrap().str().unwrap().to_string())
    };
    assert_eq!(said(&report, "polarities").as_deref(), Some("apart"));

    let method = |k: usize| {
        let name = if k < 5 { "a.m" } else { "b.m" };
        format!(",\"file_data\":{{\"method\":\"{name}\",\"instrument\":\"\",\"polarity_mixed\":false,\"mz\":null,\"rt_min\":null}}")
    };
    let files = reactors(method);
    let first = vec![signals()[0].clone()];
    let (report, _) = run(&files, &first, &[("variable", "pH")]);
    let found: Vec<(String, f64)> = strata(&report, 1)
        .iter()
        .map(|s| {
            (
                s.get("stratum").unwrap().str().unwrap().to_string(),
                number(s, "n_units"),
            )
        })
        .collect();
    assert_eq!(
        found,
        [
            ("||method a.m".to_string(), 5.0),
            ("||method b.m".to_string(), 3.0)
        ]
    );
    let (report, _) = run(
        &files,
        &first,
        &[("variable", "pH"), ("methods", "together")],
    );
    assert_eq!(strata(&report, 1).len(), 1);
    assert_eq!(number(&strata(&report, 1)[0], "n_units"), 8.0);
    assert_eq!(said(&report, "methods").as_deref(), Some("together"));
}
