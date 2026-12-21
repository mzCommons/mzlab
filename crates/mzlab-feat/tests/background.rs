//! `table.background`: invented rows placed on ions of the built-in lists (a PEG ladder, a phthalate that is also in the blank, an analyte 3 ppm from a
//! listed ion, a row that matches nothing) give the levels of `background/1`; a unit-resolution table gives no verdict from the m/z alone; the same
//! bytes come out twice; a table without the option's input is untouched (the engine only reads).

use mzlab_core::json::{parse, Value};
use mzlab_core::samples::{self as core_samples, Sample};
use mzlab_feat::background::background_text;
use mzlab_feat::recipe::Recipe;
use mzlab_feat::store::{write_table, Origin};
use mzlab_feat::table::{Aligned, CELL_ABSENT, CELL_DETECTED};

const LISTS: &[u8] = include_bytes!("../../../mzlab/web/contaminanti.json");

/// The m/z of a listed ion, by list, ion id and adduct, and its repeat count.
fn ion(list: &str, id: &str, adduct: &str, n: Option<i64>) -> f64 {
    let doc = parse(LISTS).unwrap();
    let l = doc
        .get("lists")
        .unwrap()
        .arr()
        .iter()
        .find(|l| l.get("id").and_then(Value::str) == Some(list))
        .unwrap();
    l.get("items")
        .unwrap()
        .arr()
        .iter()
        .find(|i| {
            i.get("id").and_then(Value::str) == Some(id)
                && i.get("adduct").and_then(Value::str) == Some(adduct)
                && n.is_none_or(|n| {
                    i.get("series")
                        .and_then(|s| s.get("n"))
                        .and_then(Value::f64)
                        == Some(n as f64)
                })
        })
        .and_then(|i| i.get("mz").and_then(Value::f64))
        .unwrap()
}

fn ppm(mz: f64, p: f64) -> f64 {
    mz * (1.0 + p * 1e-6)
}

/// Rows (m/z, areas in blank, s1, s2); positive-mode recipe unless `unit`.
fn table(unit: bool) -> Vec<u8> {
    let rows: Vec<(f64, [f64; 3])> = vec![
        (ion("keller", "peg", "[M+Na]+", Some(5)), [0.0, 5e5, 4e5]),
        (ion("keller", "peg", "[M+Na]+", Some(6)), [0.0, 5e5, 4e5]),
        (ion("keller", "peg", "[M+Na]+", Some(7)), [0.0, 5e5, 4e5]),
        (
            ppm(ion("additives", "dep", "[M+H]+", None), 3.0),
            [1e5, 1.5e5, 1.2e5],
        ),
        (
            ppm(ion("environment", "caffeine", "[M+H]+", None), -3.0),
            [0.0, 9e6, 8e6],
        ),
        (301.1234, [0.0, 2e6, 2e6]),
    ];
    let mut order: Vec<usize> = (0..rows.len()).collect();
    order.sort_by(|&a, &b| rows[a].0.total_cmp(&rows[b].0));
    let mut t = Aligned::with_capacity(3, rows.len());
    for &r in &order {
        t.mz.push(rows[r].0);
        t.rt.push(2.0 + r as f64);
        for a in rows[r].1 {
            t.area.push(a);
            t.height.push((a / 10.0) as f32);
            t.apex_rt.push(5.0);
            t.width.push(0.1);
            t.state
                .push(if a > 0.0 { CELL_DETECTED } else { CELL_ABSENT });
        }
    }
    let origin = Origin {
        inputs: ["blank.mzML", "s1.mzML", "s2.mzML"]
            .iter()
            .map(|n| (n.to_string(), String::new()))
            .collect(),
        ..Origin::default()
    };
    let recipe = if unit {
        Recipe::lr(0.1, 1000.0, 1000.0)
    } else {
        Recipe::default()
    };
    write_table(&t, &recipe, &origin)
}

fn samples() -> Vec<u8> {
    let c: Vec<Sample> = ["blank.mzML", "s1.mzML", "s2.mzML"]
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let mut c = Sample::new(n, &format!("{i:064x}"), i as u32 + 1);
            if i == 0 {
                c.kind = "blank".into();
            }
            c
        })
        .collect();
    core_samples::to_json(&c).into_bytes()
}

fn rows_of(text: &str) -> Vec<Value> {
    parse(text.as_bytes())
        .unwrap()
        .get("rows")
        .unwrap()
        .arr()
        .to_vec()
}

fn level_of(rows: &[Value], name: &str) -> String {
    let r = rows
        .iter()
        .find(|r| {
            r.get("bg_ion")
                .and_then(Value::str)
                .is_some_and(|s| s.starts_with(name))
        })
        .unwrap_or_else(|| panic!("{name} not listed"));
    r.get("bg_level").and_then(Value::str).unwrap().to_string()
}

#[test]
fn levels_follow_the_blank_the_ladder_and_the_mass() {
    let text = background_text(&[], &table(false), &samples(), LISTS).unwrap();
    let rows = rows_of(&text);
    assert_eq!(rows.len(), 5, "{text}"); // the analyte at 301.1234 matches nothing and is not listed
    assert_eq!(level_of(&rows, "diethyl phthalate"), "mass+blank");
    assert_eq!(level_of(&rows, "caffeine"), "mass");
    assert_eq!(
        rows.iter()
            .filter(|r| r.get("bg_level").and_then(Value::str) == Some("mass+series"))
            .count(),
        3,
        "{text}"
    );
    assert!(text.contains("\"schema\":\"background/1\""));
    // the ppm error is the one placed
    let caf = rows
        .iter()
        .find(|r| {
            r.get("bg_ion")
                .and_then(Value::str)
                .is_some_and(|s| s.starts_with("caffeine"))
        })
        .unwrap();
    assert!((caf.get("bg_ppm").and_then(Value::f64).unwrap() + 3.0).abs() < 0.01);
    assert_eq!(
        text,
        background_text(&[], &table(false), &samples(), LISTS).unwrap()
    );
}

#[test]
fn without_samples_the_blank_is_not_judged() {
    let text = background_text(&[], &table(false), &[], LISTS).unwrap();
    assert_eq!(level_of(&rows_of(&text), "diethyl phthalate"), "mass");
    assert!(text.contains("\"blank_files\":false"));
}

#[test]
fn a_unit_resolution_table_gives_no_verdict_from_the_mass_alone() {
    let text = background_text(&[], &table(true), &[], LISTS).unwrap();
    let rows = rows_of(&text);
    assert!(
        rows.iter()
            .filter(|r| r
                .get("bg_ion")
                .and_then(Value::str)
                .is_some_and(|s| s.starts_with("caffeine")))
            .all(|r| r.get("bg_level").and_then(Value::str) == Some("")),
        "{text}"
    );
    assert!(text.contains("unit resolution"), "{text}");
}

#[test]
fn a_polarity_or_a_list_outside_the_choice_is_refused() {
    let p = |k: &str, v: &str| vec![(k.to_string(), Value::Str(v.into()))];
    let e = background_text(&p("polarity", "both"), &table(false), &[], LISTS).unwrap_err();
    assert_eq!(e.key, "error.stats.param");
    let none = background_text(&p("lists", "environment"), &table(false), &[], LISTS).unwrap();
    assert!(!none.contains("diethyl phthalate"), "{none}");
}
