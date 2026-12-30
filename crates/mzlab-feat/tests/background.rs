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

/// The `samples/1` of the files of `table`; `order` lists the files as the document names them (the table keeps its own order).
fn samples_in(order: &[usize]) -> Vec<u8> {
    let names = ["blank.mzML", "s1.mzML", "s2.mzML"];
    let c: Vec<Sample> = order
        .iter()
        .enumerate()
        .map(|(pos, &i)| {
            let mut c = Sample::new(names[i], &format!("{i:064x}"), pos as u32 + 1);
            if i == 0 {
                c.kind = "blank".into();
            }
            c
        })
        .collect();
    core_samples::to_json(&c).into_bytes()
}

fn samples() -> Vec<u8> {
    samples_in(&[0, 1, 2])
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

#[test]
fn the_order_of_the_samples_document_does_not_change_the_verdict() {
    // same files, listed in the reverse order in `samples/1`: the roles come from the file, not from the position
    let straight = background_text(&[], &table(false), &samples(), LISTS).unwrap();
    for order in [[2, 1, 0], [1, 0, 2], [1, 2, 0]] {
        let text = background_text(&[], &table(false), &samples_in(&order), LISTS).unwrap();
        assert_eq!(text, straight, "order {order:?}");
    }
    assert_eq!(
        level_of(&rows_of(&straight), "diethyl phthalate"),
        "mass+blank"
    );
}

#[test]
fn a_file_the_samples_do_not_know_is_neither_blank_nor_sample() {
    // the blank is absent from the document: no blank rule, said in the choices
    let text = background_text(&[], &table(false), &samples_in(&[1, 2]), LISTS).unwrap();
    assert!(text.contains("\"blank_files\":false"), "{text}");
    assert!(
        text.contains("1 table file(s) are not in the samples document"),
        "{text}"
    );
    assert_eq!(level_of(&rows_of(&text), "diethyl phthalate"), "mass");
    // a document that names none of the files is refused, not read by position
    let other = core_samples::to_json(&[Sample::new("other.mzML", &format!("{:064x}", 9), 1)]);
    let e = background_text(&[], &table(false), other.as_bytes(), LISTS).unwrap_err();
    assert_eq!(e.key, "error.badSamples");
}

/// One positive-mode row on the m/z of an ion of the built-in lists.
fn one_row(mz: f64) -> Vec<u8> {
    let mut t = Aligned::with_capacity(1, 1);
    t.mz.push(mz);
    t.rt.push(5.0);
    t.area.push(1e6);
    t.height.push(1e5);
    t.apex_rt.push(5.0);
    t.width.push(0.1);
    t.state.push(CELL_DETECTED);
    let origin = Origin {
        inputs: vec![("a.mzML".into(), String::new())],
        ..Origin::default()
    };
    write_table(&t, &Recipe::default(), &origin)
}

#[test]
fn a_chosen_list_that_is_not_background_stays_out() {
    // chlorpyrifos [M+H]+ is a pesticide residue: not a background candidate by default, and not by choosing its list either
    let table = one_row(349.93356);
    let p = |v: &str| vec![("lists".to_string(), Value::Str(v.into()))];
    for params in [vec![], p("pesticides"), p("pesticides,environment")] {
        let text = background_text(&params, &table, &[], LISTS).unwrap();
        assert!(rows_of(&text).is_empty(), "{text}");
        assert!(!text.contains("chlorpyrifos {"), "{text}");
    }
    let text = background_text(&p("pesticides"), &table, &[], LISTS).unwrap();
    assert!(text.contains("list(s) pesticides left out"), "{text}");
}

/// A table with one row per m/z (one file), in the order given.
fn rows_at(mzs: &[f64]) -> Vec<u8> {
    let mut t = Aligned::with_capacity(1, mzs.len());
    for (k, &mz) in mzs.iter().enumerate() {
        t.mz.push(mz);
        t.rt.push(2.0 + k as f64);
        t.area.push(1e6);
        t.height.push(1e5);
        t.apex_rt.push(5.0);
        t.width.push(0.1);
        t.state.push(CELL_DETECTED);
    }
    let origin = Origin {
        inputs: vec![("a.mzML".into(), String::new())],
        ..Origin::default()
    };
    write_table(&t, &Recipe::default(), &origin)
}

/// A PEG ladder of negative formate adducts (computed from the formula) keeps the series evidence and says the adducts are predicted; an observed ion does not.
#[test]
fn a_predicted_adduct_keeps_its_series_level_and_is_flagged() {
    let neg = vec![("polarity".to_string(), Value::Str("neg".into()))];
    let hcoo: Vec<f64> = [3, 4, 5]
        .iter()
        .map(|&n| ion("keller", "peg", "[M+HCOO]-", Some(n)))
        .collect();
    let text = background_text(&neg, &rows_at(&hcoo), &[], LISTS).unwrap();
    let rows = rows_of(&text);
    assert_eq!(rows.len(), 3, "{text}");
    for r in &rows {
        assert_eq!(r.get("bg_level").and_then(Value::str), Some("mass+series"));
        assert_eq!(r.get("bg_predicted").and_then(Value::bool), Some(true));
        let why = r.get("bg_reason").and_then(Value::str).unwrap();
        assert!(why.contains("predicted adduct"), "{why}");
    }
    let obs = ion("keller", "peg", "[M+Na]+", Some(5));
    let text = background_text(&[], &rows_at(&[obs]), &[], LISTS).unwrap();
    let rows = rows_of(&text);
    assert_eq!(rows.len(), 1, "{text}");
    assert!(rows[0].get("bg_predicted").is_none() && !text.contains("predicted adduct"));
}

/// Three members of one ethoxylated alkylamine (C12, 2 to 4 units), the rows 1 to 3 of a table with a time each.
fn family_table() -> Vec<u8> {
    let mut t = Aligned::with_capacity(1, 3);
    for n in 2..=4 {
        t.mz.push(ion("additives", "alkylamine_eo_c12", "[M+H]+", Some(n)));
        t.rt.push(n as f64);
        t.area.push(1e5);
        t.height.push(1e4);
        t.apex_rt.push(n as f32);
        t.width.push(0.1);
        t.state.push(CELL_DETECTED);
    }
    let origin = Origin {
        inputs: vec![("s1.mzML".to_string(), String::new())],
        ..Origin::default()
    };
    write_table(&t, &Recipe::default(), &origin)
}

#[test]
fn published_fragments_are_evidence_and_never_a_confirmation() {
    let dodecyl = ion("additives", "alkylamine_eo_c12", "[M+H]+", Some(2));
    let other = ion("additives", "alkylamine_eo_c12", "[M+H]+", Some(3));
    // row 1: the fragments of the family; row 2: a spectrum of something else with the same precursor; row 3: no spectrum
    let mgf = format!(
        "BEGIN IONS\nPEPMASS={dodecyl:.5}\nRTINSECONDS=121\n88.0758 900\n106.0862 1000\n256.2635 300\nEND IONS\n\
         BEGIN IONS\nPEPMASS={other:.5}\nRTINSECONDS=180\n57.0704 1000\n71.0855 500\n88.0757 1\nEND IONS\n"
    );
    let text = mzlab_feat::background::background_text_full(
        &[],
        &family_table(),
        &[],
        LISTS,
        None,
        &[],
        mgf.as_bytes(),
    )
    .unwrap();
    let doc = parse(text.as_bytes()).unwrap();
    let rows = doc.get("rows").unwrap().arr();
    assert_eq!(rows.len(), 3);
    let count = |r: &Value| r.get("bg_fragments").map(|v| v.arr().len());
    let level = |r: &Value| r.get("bg_level").and_then(Value::str).unwrap().to_string();
    assert_eq!(
        (count(&rows[0]), level(&rows[0])),
        (Some(3), "mass+series".to_string())
    );
    // a peak under 1 % of the base peak does not count, and the series no longer raises this row
    assert_eq!(
        (count(&rows[1]), level(&rows[1])),
        (Some(0), "mass".to_string())
    );
    assert_eq!(count(&rows[2]), None);
    let reason = rows[0].get("bg_reason").and_then(Value::str).unwrap();
    assert!(reason.contains("other isomers can also give"), "{reason}");
    assert!(text.contains("\"bg_fragments_listed\":3"), "{text}");
}
