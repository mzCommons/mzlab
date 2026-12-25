//! `plausible/1`: a clean table flags nothing; each broken value is flagged by its own check and by that one only.

use mzlab_core::json::{parse, Value};
use mzlab_feat::plausible::{self, Limits, IDS};
use mzlab_feat::table::{Aligned, CELL_ABSENT, CELL_DETECTED, CELL_NA};

/// Rows `(mz, rt)` with two files; every cell is a detected peak of area 1000 and width 0.1 min.
fn table(rows: &[(f64, f64)]) -> Aligned {
    let mut t = Aligned::with_capacity(2, rows.len());
    for &(mz, rt) in rows {
        t.mz.push(mz);
        t.rt.push(rt);
        for _ in 0..2 {
            t.area.push(1000.0);
            t.height.push(100.0);
            t.apex_rt.push(rt as f32);
            t.width.push(0.1);
            t.state.push(CELL_DETECTED);
        }
    }
    t
}

/// Count and flag of a check in the text.
fn read(t: &Aligned, tol: f64) -> Vec<(String, i64, String)> {
    let text = plausible::to_json(
        t,
        false,
        &Limits {
            mz_tol_da: Some(tol),
            ..Limits::default()
        },
    );
    let j = parse(text.as_bytes()).expect("json");
    assert_eq!(j.get("schema").and_then(Value::str), Some("plausible/1"));
    let list = j.get("checks").map(|c| c.arr()).expect("checks");
    list.iter()
        .map(|c| {
            (
                c.get("id").and_then(Value::str).unwrap().to_string(),
                c.get("count").and_then(|x| x.f64()).unwrap() as i64,
                c.get("flag").and_then(Value::str).unwrap().to_string(),
            )
        })
        .collect()
}

fn only(got: &[(String, i64, String)], id: &str) {
    for (i, n, f) in got {
        if i == id {
            assert_eq!(
                (*n, f.as_str()),
                (1, if id == "empty_rows" { "note" } else { "warn" }),
                "{id}"
            );
        } else if i != "ppm_error" {
            assert_eq!(
                (*n, f.as_str()),
                (0, "ok"),
                "{i} should be clean when {id} is broken"
            );
        }
    }
}

#[test]
fn clean_table_is_ok_and_ppm_has_no_identity_to_read() {
    let got = read(&table(&[(200.1, 5.0), (300.2, 6.0)]), 0.005);
    assert_eq!(got.iter().map(|g| g.0.as_str()).collect::<Vec<_>>(), IDS);
    for (i, n, f) in &got {
        assert_eq!(*n, 0, "{i}");
        assert_eq!(f, if i == "ppm_error" { "na" } else { "ok" }, "{i}");
    }
}

#[test]
fn each_broken_value_has_its_own_check() {
    let mut t = table(&[(200.1, 5.0), (300.2, 6.0)]);
    t.area[0] = f64::NAN;
    only(&read(&t, 0.005), "non_finite");
    let t = table(&[(200.1, 5.0), (3.0, 6.0)]);
    only(&read(&t, 0.005), "mz_range");
    let t = table(&[(200.1, 5.0), (300.2, 6000.0)]);
    only(&read(&t, 0.005), "rt_range");
    let mut t = table(&[(200.1, 5.0), (300.2, 6.0)]);
    t.height[0] = -1.0;
    only(&read(&t, 0.005), "negative");
    let mut t = table(&[(200.1, 5.0), (300.2, 6.0)]);
    t.width[0] = 0.0;
    only(&read(&t, 0.005), "peak_shape");
    let mut t = table(&[(200.1, 5.0), (300.2, 6.0)]);
    for c in 0..2 {
        t.area[c] = 0.0;
        t.height[c] = 0.0;
        t.state[c] = CELL_ABSENT;
        t.apex_rt[c] = f32::NAN;
        t.width[c] = f32::NAN;
    }
    only(&read(&t, 0.005), "empty_rows");
}

#[test]
fn ppm_error_is_read_only_with_identity_and_accurate_mass() {
    let mut t = table(&[(200.1, 5.0), (300.2, 6.0)]);
    let h = mzlab_core::elements::adducts()[0].1;
    // row 1 is exact, row 2 is 100 ppm off
    t.ident.neutral = vec![200.1 - h, 300.2 - h + 0.03];
    t.ident.ion = vec![1, 1];
    t.ident.src = vec![1, 1];
    let got = read(&t, 0.005);
    assert_eq!(
        got.iter()
            .find(|g| g.0 == "ppm_error")
            .map(|g| (g.1, g.2.as_str())),
        Some((1, "warn"))
    );
    // unit resolution: the same table says nothing about ppm
    let got = read(&t, 0.3);
    assert_eq!(
        got.iter()
            .find(|g| g.0 == "ppm_error")
            .map(|g| g.2.as_str()),
        Some("na")
    );
}

#[test]
fn same_table_same_bytes() {
    let t = table(&[(200.1, 5.0)]);
    let l = Limits::default();
    assert_eq!(
        plausible::to_json(&t, false, &l),
        plausible::to_json(&t, false, &l)
    );
}

#[test]
fn limits_come_from_the_options_text() {
    let l = Limits::from_json(r#"{"mz_min":100,"mz_max":400,"rt_max":10,"width_max":1,"ppm_max":5,"mz_tol_da":0.3,"bad":1}"#).unwrap();
    assert_eq!(
        (
            l.mz_min,
            l.mz_max,
            l.rt_max,
            l.width_max,
            l.ppm_max,
            l.mz_tol_da.unwrap()
        ),
        (100.0, 400.0, 10.0, 1.0, 5.0, 0.3)
    );
    assert_eq!(Limits::from_json("").unwrap(), Limits::default());
    // a key that is zero, negative or not a number keeps the default
    assert_eq!(
        Limits::from_json(r#"{"mz_max":0,"rt_max":-1,"ppm_max":"x"}"#).unwrap(),
        Limits::default()
    );
    // a narrower band flags what the default accepts
    let t = table(&[(200.1, 5.0), (900.0, 6.0)]);
    let json = plausible::to_json(
        &t,
        false,
        &Limits {
            mz_max: 400.0,
            ..Limits::default()
        },
    );
    assert!(
        json.contains("\"id\":\"mz_range\",\"flag\":\"warn\",\"count\":1,\"limit\":[20,400]"),
        "{json}"
    );
}

#[test]
fn the_recipe_of_the_table_decides_the_resolution_when_no_tolerance_is_given() {
    let mut t = table(&[(200.1, 5.0)]);
    t.ident.neutral = vec![200.1];
    t.ident.ion = vec![1];
    t.ident.src = vec![1];
    let skipped = |unit: bool, tol: Option<f64>| {
        let j = plausible::to_json(
            &t,
            unit,
            &Limits {
                mz_tol_da: tol,
                ..Limits::default()
            },
        );
        j.contains("\"id\":\"ppm_error\",\"flag\":\"na\"")
    };
    assert!(!skipped(false, None) && skipped(true, None));
    // an explicit tolerance wins over the recipe
    assert!(skipped(false, Some(0.3)) && !skipped(true, Some(0.005)));
}

/// The text the browser asks for (`plausible_text` with the parameters of the step as JSON) is the engine text under the same limits, and the same bytes twice.
#[test]
fn plausible_text_of_the_step_parameters_is_the_engine_text() {
    use mzlab_feat::recipe::Recipe;
    use mzlab_feat::store::{write_table, Origin};
    let t = table(&[(200.1, 5.0), (3.0, 7.0), (410.4, 900.0)]);
    let bytes = write_table(&t, &Recipe::default(), &Origin::default());
    let params = |s: &str| match parse(s.as_bytes()).unwrap() {
        Value::Obj(o) => o,
        _ => unreachable!(),
    };
    let none = plausible::plausible_text(&params("{}"), &bytes).unwrap();
    assert_eq!(none, plausible::to_json(&t, false, &Limits::default()));
    let tight =
        plausible::plausible_text(&params(r#"{"mz_max":300,"mz_tol_da":0.005}"#), &bytes).unwrap();
    let limits = Limits {
        mz_max: 300.0,
        mz_tol_da: Some(0.005),
        ..Limits::default()
    };
    assert_eq!(tight, plausible::to_json(&t, false, &limits));
    assert_ne!(tight, none);
    assert_eq!(
        tight,
        plausible::plausible_text(&params(r#"{"mz_max":300,"mz_tol_da":0.005}"#), &bytes).unwrap()
    );
}

/// A file that does not cover the RT of a row has no value there (area NaN, state `CELL_NA`): the row is as good as the others.
#[test]
fn a_cell_that_was_not_measured_is_no_wrong_value() {
    let mut t = table(&[(200.0, 5.0), (300.0, 6.0)]);
    t.state[1] = CELL_NA;
    t.area[1] = f64::NAN;
    t.height[1] = f32::NAN;
    assert!(read(&t, 0.005).iter().all(|(_, n, _)| *n == 0));
}
