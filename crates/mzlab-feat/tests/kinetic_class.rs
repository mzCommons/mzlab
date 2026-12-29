//! `table.kinetic_class@1` (`kinetic-class/1`) on an invented time course: the four classes, the dark and blank rules, replicate means with their n, a file with no
//! time that never counts as 0, shared controls, two conditions, and the same bytes on every run.

use mzlab_core::json::{parse, Value};
use mzlab_core::samples::{to_json, Sample};
use mzlab_feat::flow_kinetic_class::falls::fall_of;
use mzlab_feat::flow_kinetic_class::{falls_needed, kinetic_class_text, kinetic_class_text_from};
use mzlab_feat::flow_kinetic_cols::kinetic_class_block;
use mzlab_feat::recipe::Recipe;
use mzlab_feat::store::{write_table, Origin};
use mzlab_feat::table::{Aligned, CELL_ABSENT, CELL_DETECTED};

/// name, kind, series, time in minutes
const FILES: [(&str, &str, &str, Option<f64>); 14] = [
    ("T0", "t0", "", Some(0.0)),
    ("BLK", "blank", "", None),
    ("DRK", "dark", "", None),
    ("A_10", "sample", "A", Some(10.0)),
    ("A_10b", "sample", "A", Some(10.0)),
    ("A_30", "sample", "A", Some(30.0)),
    ("A_60", "sample", "A", Some(60.0)),
    ("A_120", "sample", "A", Some(120.0)),
    ("A_240", "sample", "A", Some(240.0)),
    ("A_x", "sample", "A", None),
    ("B_10", "sample", "B", Some(10.0)),
    ("B_30", "sample", "B", Some(30.0)),
    ("B_60", "sample", "B", Some(60.0)),
    ("B_120", "sample", "B", Some(120.0)),
];

/// Areas in the order of `FILES` (A_x has no time: its huge value must never reach a result; the blank holds 1e3 of noise, so the pseudocount is 3e3).
const ROWS: [(&str, [f64; 14]); 7] = [
    (
        "bell",
        [
            0.0, 1e3, 0.0, 1e5, 1e5, 6e5, 9e5, 4e5, 5e4, 9e9, 0.0, 0.0, 0.0, 0.0,
        ],
    ),
    (
        "rising",
        [
            0.0, 1e3, 0.0, 2e4, 2e4, 6e4, 9e4, 1e5, 1e5, 9e9, 0.0, 0.0, 0.0, 0.0,
        ],
    ),
    (
        "parent",
        [
            1e6, 1e3, 0.0, 8e5, 8e5, 5e5, 2e5, 5e4, 1e4, 9e9, 1e6, 9e5, 8e5, 7e5,
        ],
    ),
    (
        "flat",
        [
            5e5, 1e3, 0.0, 5e5, 5e5, 5e5, 5e5, 5e5, 5e5, 9e9, 5e5, 5e5, 5e5, 5e5,
        ],
    ),
    (
        "in_blank",
        [
            0.0, 4e5, 0.0, 1e5, 1e5, 4e5, 5e5, 6e5, 6e5, 9e9, 0.0, 0.0, 0.0, 0.0,
        ],
    ),
    (
        "in_dark",
        [
            0.0, 1e3, 6e5, 1e5, 1e5, 4e5, 5e5, 6e5, 8e5, 9e9, 0.0, 0.0, 0.0, 0.0,
        ],
    ),
    (
        "only_b",
        [
            0.0, 1e3, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 9e9, 1e5, 6e5, 9e5, 4e5,
        ],
    ),
];

fn inputs() -> (Vec<u8>, Vec<u8>) {
    let mut t = Aligned::with_capacity(FILES.len(), ROWS.len());
    for (i, (_, areas)) in ROWS.iter().enumerate() {
        t.mz.push(300.0 + i as f64);
        t.rt.push(5.0 + i as f64 * 0.1);
        for &a in areas {
            t.area.push(a);
            t.height.push((a / 10.0) as f32);
            t.apex_rt.push(5.0);
            t.width.push(0.1);
            t.state
                .push(if a > 0.0 { CELL_DETECTED } else { CELL_ABSENT });
        }
    }
    let origin = Origin {
        inputs: FILES
            .iter()
            .map(|f| (f.0.to_string(), String::new()))
            .collect(),
        ..Origin::default()
    };
    let samples: Vec<Sample> = FILES
        .iter()
        .enumerate()
        .map(|(i, (name, kind, series, time))| {
            let mut s = Sample::new(name, "", i as u32 + 1);
            s.kind = kind.to_string();
            s.series = series.to_string();
            s.set_time(*time, "min");
            s
        })
        .collect();
    (
        write_table(&t, &Recipe::default(), &origin),
        to_json(&samples).into_bytes(),
    )
}

fn run(params: &[(String, Value)]) -> Value {
    let (table, samples) = inputs();
    let text = kinetic_class_text(params, "table.mzfeat", &table, Some(&samples)).unwrap();
    parse(text.as_bytes()).unwrap()
}

fn row(doc: &Value, i: usize) -> &Value {
    &doc.get("rows").unwrap().arr()[i]
}

fn class(doc: &Value, i: usize) -> &str {
    row(doc, i).get("class").and_then(Value::str).unwrap()
}

fn cond<'a>(doc: &'a Value, i: usize, name: &str) -> &'a Value {
    row(doc, i)
        .get("by_condition")
        .unwrap()
        .arr()
        .iter()
        .find(|c| c.get("condition").and_then(Value::str) == Some(name))
        .unwrap()
}

#[test]
fn the_four_classes_and_the_rules_that_gave_them() {
    let d = run(&[]);
    let got: Vec<&str> = (0..ROWS.len()).map(|i| class(&d, i)).collect();
    assert_eq!(
        got,
        [
            "bell",
            "rising",
            "decreasing",
            "background",
            "background",
            "background",
            "bell"
        ]
    );
    let why = |i: usize, c: &str| {
        cond(&d, i, c)
            .get("reasons")
            .unwrap()
            .arr()
            .iter()
            .map(|r| r.str().unwrap().to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(why(2, "A"), ["present_at_t0"]);
    assert_eq!(why(3, "A"), ["present_at_t0", "flat"]);
    assert_eq!(why(4, "A"), ["blank_level"]);
    assert_eq!(why(5, "A"), ["dark_level"]);
    // a row that is bell in one condition only is bell, and says which condition gave it
    assert_eq!(row(&d, 6).get("condition").and_then(Value::str), Some("B"));
    assert_eq!(
        cond(&d, 6, "A").get("class").and_then(Value::str),
        Some("background")
    );
    // every row is kept
    assert_eq!(d.get("rows").unwrap().arr().len(), ROWS.len());
}

#[test]
fn the_numbers_use_replicate_means_and_never_count_a_file_with_no_time_as_zero() {
    let d = run(&[]);
    let a = cond(&d, 0, "A");
    let f = |k: &str| a.get(k).and_then(Value::f64).unwrap();
    assert_eq!(
        f("max_treated"),
        9e5,
        "the 9e9 of the file with no time is not a point"
    );
    assert_eq!(f("t_max_min"), 60.0);
    let n: Vec<f64> = a
        .get("n")
        .unwrap()
        .arr()
        .iter()
        .map(|v| v.f64().unwrap())
        .collect();
    assert_eq!(
        n,
        [1.0, 2.0, 1.0, 1.0, 1.0, 1.0],
        "T0, then 10 min with two replicates"
    );
    let c = &d.get("conditions").unwrap().arr()[0];
    assert_eq!(
        c.get("ignored_no_time").unwrap().arr()[0].str(),
        Some("A_x")
    );
    // no dark column of its own: the shared dark control is used and the ratio is printed
    assert!(f("treated_dark") > 3.0);
    // a bell and a decreasing row carry t1/2 with an interval; a rising one does not
    assert!(f("t_half_min") > 0.0);
    assert!(cond(&d, 2, "A").get("t_half_ci").unwrap().arr().len() == 2);
    assert!(matches!(
        cond(&d, 1, "A").get("t_half_min"),
        Some(Value::Null)
    ));
}

#[test]
fn the_defaults_are_printed_and_a_given_threshold_changes_the_class() {
    let d = run(&[]);
    let keys: Vec<&str> = d
        .get("choices")
        .unwrap()
        .arr()
        .iter()
        .map(|c| c.get("key").and_then(Value::str).unwrap())
        .collect();
    for k in [
        "quantity",
        "factor",
        "floor",
        "pseudocount",
        "level_statistic",
        "class_rules",
        "row_class",
    ] {
        assert!(keys.contains(&k), "{k} is not in choices");
    }
    assert_eq!(
        d.get("params").unwrap().get("factor").and_then(Value::f64),
        Some(3.0)
    );
    // a factor so large that nothing reaches it makes every row background
    let strict = run(&[("factor".to_string(), Value::Num(1e6))]);
    assert!((0..ROWS.len()).all(|i| class(&strict, i) != "bell" && class(&strict, i) != "rising"));
}

#[test]
fn the_same_bytes_on_every_run_and_refusals_with_a_key() {
    let (table, samples) = inputs();
    let a = kinetic_class_text(&[], "table.mzfeat", &table, Some(&samples)).unwrap();
    assert_eq!(
        a,
        kinetic_class_text(&[], "table.mzfeat", &table, Some(&samples)).unwrap()
    );
    let bad = kinetic_class_text(
        &[("factor".to_string(), Value::Num(0.0))],
        "t.mzfeat",
        &table,
        Some(&samples),
    )
    .unwrap_err();
    assert_eq!(bad.key, "err.compare.param");
    let q = kinetic_class_text(
        &[("quantity".to_string(), Value::Str("peak".into()))],
        "t.mzfeat",
        &table,
        Some(&samples),
    )
    .unwrap_err();
    assert_eq!(q.key, "err.compare.param");
    // no treated sample at all
    let none: Vec<Sample> = Vec::new();
    let e =
        kinetic_class_text(&[], "t.mzfeat", &table, Some(to_json(&none).as_bytes())).unwrap_err();
    assert_eq!(e.key, "err.kinclass.noTreated");
}

/// The page and the CLI fit the falls apart from the text, in shares: the same bytes, also with the noise rule, whose second look at the classes fits nothing.
#[test]
fn the_falls_fitted_apart_give_the_same_bytes() {
    let (table, samples) = inputs();
    let (name, sm) = ("table.mzfeat", Some(&samples[..]));
    let noise = "{\"noise_area\":[3e3,3e3,3e3,3e3,3e3,3e3,3e3],\"note\":\"\"}";
    for params in [
        vec![],
        vec![("factor".to_string(), Value::Num(1.5))],
        vec![("row_noise".to_string(), Value::Str(noise.into()))],
    ] {
        let points = falls_needed(&params, name, &table, sm).unwrap();
        assert!(!points.is_empty());
        let falls: Vec<_> = points.iter().map(|p| fall_of(p)).collect();
        assert_eq!(
            kinetic_class_text_from(&params, name, &table, sm, falls.clone()).unwrap(),
            kinetic_class_text(&params, name, &table, sm).unwrap()
        );
        let block = |f| kinetic_class_block(&params, name, &table, sm, f).unwrap();
        assert_eq!(
            block(Some(falls.clone())).to_bytes(),
            block(None).to_bytes()
        );
        // the falls of another table are refused
        let short = falls[1..].to_vec();
        assert!(kinetic_class_text_from(&params, name, &table, sm, short).is_err());
    }
}

#[test]
fn before_and_after_alone_is_a_decrease_only_when_it_falls() {
    let names = ["T0", "S_60min"];
    let rows = [[1e6, 1.02e6], [1e5, 2.5e5], [1e6, 9e5], [1e6, 3e5]];
    let mut t = Aligned::with_capacity(names.len(), rows.len());
    for (i, areas) in rows.iter().enumerate() {
        t.mz.push(300.0 + i as f64);
        t.rt.push(5.0 + i as f64);
        for &a in areas {
            t.area.push(a);
            t.height.push((a / 10.0) as f32);
            t.apex_rt.push(5.0);
            t.width.push(0.1);
            t.state.push(CELL_DETECTED);
        }
    }
    let origin = Origin {
        inputs: names
            .iter()
            .map(|n| (n.to_string(), String::new()))
            .collect(),
        ..Origin::default()
    };
    let table = write_table(&t, &Recipe::default(), &origin);
    let params = [("pseudocount".to_string(), Value::Num(1e3))];
    let text = kinetic_class_text(&params, "table.mzfeat", &table, None).unwrap();
    let d = parse(text.as_bytes()).unwrap();
    let got: Vec<&str> = (0..rows.len()).map(|i| class(&d, i)).collect();
    assert_eq!(
        got,
        ["background", "background", "background", "decreasing"]
    );
}
