//! `tp.pillars@1` (`pillars/1`) on a `.mzfeat` with the blocks `tp/2` and `interp/1` written by the real store on invented rows: each pillar says
//! supports, against or no_data with the reason, the rows are never removed, the defaults are printed, a given threshold changes a sign, and a file
//! without the blocks is refused with the keys of `tp.network`.

use mzlab_core::json::{parse, Value};
use mzlab_core::samples::{propose, to_json};
use mzlab_feat::flow_pillars::pillars_text;
use mzlab_feat::interp::store::append;
use mzlab_feat::recipe::Recipe;
use mzlab_feat::store::{write_table, Origin, Slice};
use mzlab_feat::table::{Aligned, CELL_ABSENT, CELL_DETECTED};
use mzlab_feat::tp::{TpBlock, ST_PARENT, ST_TP};

const NAMES: [&str; 7] = [
    "X_blank",
    "X_TiO2_t000min",
    "X_TiO2_t005min",
    "X_TiO2_t010min",
    "X_TiO2_t020min",
    "X_TiO2_t040min",
    "X_TiO2_t080min",
];
const RULES: &[u8] = include_bytes!("../../../TP_Mine/data/regole_tp_3.json");

/// The parent (decays), +O earlier (rises), +2O later (rises), -2H present at t0 (falls).
#[rustfmt::skip]
const ROWS: [(f64, f64, [f64; 7]); 4] = [
    (317.1642, 5.0, [1e3, 1e7, 8e6, 6e6, 4e6, 2e6, 5e5]),
    (333.1591, 4.5, [1e3, 0.0, 2e5, 5e5, 8e5, 9e5, 9e5]),
    (349.1540, 6.0, [1e3, 0.0, 0.0, 1e5, 3e5, 6e5, 1e6]),
    (315.1485, 5.1, [1e3, 9e5, 7e5, 5e5, 3e5, 2e5, 1e5]),
];

fn samples() -> Vec<u8> {
    let files: Vec<_> = NAMES
        .iter()
        .map(|n| (n.to_string(), String::new(), String::new()))
        .collect();
    to_json(&propose(&files)).into_bytes()
}

fn table() -> Vec<u8> {
    table_with_blank(None)
}

/// The same series; `blank` replaces the blank value of every row (0 = nothing detected in the blank file).
fn table_with_blank(blank: Option<f64>) -> Vec<u8> {
    let mut t = Aligned::with_capacity(NAMES.len(), ROWS.len());
    for (mz, rt, a) in ROWS {
        t.mz.push(mz);
        t.rt.push(rt);
        for (k, v) in a.into_iter().enumerate() {
            let v = if k == 0 { blank.unwrap_or(v) } else { v };
            t.area.push(v);
            t.height.push((v / 10.0) as f32);
            t.apex_rt.push(rt as f32);
            t.width.push(0.1);
            t.state
                .push(if v > 0.0 { CELL_DETECTED } else { CELL_ABSENT });
        }
    }
    t.tp = TpBlock {
        status: vec![ST_PARENT, ST_TP, ST_TP, ST_TP],
        notes: vec![0; 4],
        via: vec![0; 4],
        kinship: vec![0; 4],
        parent_row: 0,
        ..TpBlock::default()
    };
    let names: Vec<(String, String)> = NAMES
        .iter()
        .map(|n| (format!("{n}.mzML"), String::new()))
        .collect();
    write_table(
        &t,
        &Recipe::default(),
        &Origin {
            inputs: names,
            ..Origin::default()
        },
    )
}

fn with_interp(bytes: &[u8]) -> Vec<u8> {
    let row = |id: u32, ion: &str, vs: &str, scans: &str| {
        let s = format!(
            "{{\"id\":{id},\"change\":{{\"delta\":\"d{id}\",\"neutral_formula\":\"x\",\"ion_formula\":\"{ion}\",\"ppm\":0.3,\"source\":\"rule\",\"alternatives\":[]}},\"ms2\":{{\"scans\":{scans}}},\"vs_parent\":{vs},\"hidden\":null}}"
        );
        (id, s)
    };
    let rows = vec![
        row(2, "C13H25N4O4S", "{\"ref\":\"dda\",\"cos_mod\":0.81,\"entropy\":0.7,\"equal\":[100.1,116.2],\"shifted\":[132.2],\"losses\":[]}", "[{}]"),
        row(3, "C13H25N4O5S", "null", "[]"),
        row(4, "C13H23N4O3S", "{\"ref\":\"dda\",\"cos_mod\":0.1,\"entropy\":0.1,\"equal\":[],\"shifted\":[],\"losses\":[]}", "[{}]"),
    ];
    let meta = "{\"version\":1,\"parent\":{\"ion_formula\":\"C13H25N4O3S\",\"mz\":317.1642}}";
    let mut out = Vec::new();
    append(&mut Slice(bytes), bytes.len() as u64, &mut out, meta, &rows).unwrap();
    out
}

fn run(params: &[(String, Value)]) -> Value {
    run_on(&table(), params)
}

fn run_on(table: &[u8], params: &[(String, Value)]) -> Value {
    let file = with_interp(table);
    let s = samples();
    parse(
        pillars_text(params, "series.mzfeat", &file, Some(&s), RULES)
            .unwrap()
            .as_bytes(),
    )
    .unwrap()
}

fn signs(v: &Value, id: i64) -> [(String, String); 3] {
    let r = v
        .get("rows")
        .unwrap()
        .arr()
        .iter()
        .find(|r| r.get("id").and_then(Value::f64) == Some(id as f64))
        .unwrap();
    ["ms2", "rt", "kinetics"].map(|k| {
        let p = r.get(k).unwrap();
        (
            p.get("sign").and_then(Value::str).unwrap().to_string(),
            p.get("reason").and_then(Value::str).unwrap().to_string(),
        )
    })
}

fn pair(a: &str, b: &str) -> (String, String) {
    (a.to_string(), b.to_string())
}

#[test]
fn each_pillar_says_supports_against_or_no_data_with_its_reason() {
    let v = run(&[text_param("phase", "reversed")]);
    assert_eq!(v.get("schema").and_then(Value::str), Some("pillars/1"));
    assert_eq!(
        v.get("rows").unwrap().arr().len(),
        3,
        "every interpreted row is kept"
    );
    assert_eq!(
        signs(&v, 2),
        [
            pair("supports", "cosine"),
            pair("supports", "same_side"),
            pair("supports", "rises_as_parent_decays")
        ]
    );
    assert_eq!(
        signs(&v, 3),
        [
            pair("no_data", "no_ms2"),
            pair("against", "other_side"),
            pair("supports", "rises_as_parent_decays")
        ]
    );
    assert_eq!(
        signs(&v, 4),
        [
            pair("against", "little_in_common"),
            pair("no_data", "within_margin"),
            pair("against", "does_not_rise")
        ]
    );
    let by = v
        .get("counts")
        .unwrap()
        .get("by_supports")
        .unwrap()
        .arr()
        .iter()
        .map(|x| x.f64().unwrap() as i64)
        .collect::<Vec<_>>();
    assert_eq!(by, [1, 1, 0, 1]);
    let parent = v.get("parent").unwrap();
    assert_eq!(parent.get("class").and_then(Value::str), Some("decreasing"));
}

#[test]
fn the_defaults_are_printed_and_a_given_threshold_changes_the_sign() {
    let v = run(&[]);
    let keys: Vec<&str> = v
        .get("choices")
        .unwrap()
        .arr()
        .iter()
        .filter_map(|c| c.get("key").and_then(Value::str))
        .collect();
    for k in [
        "cos_min",
        "shared_min",
        "rt_margin",
        "factor",
        "drop",
        "floor",
        "condition",
        "pillar_rules",
    ] {
        assert!(keys.contains(&k), "{k} is logged");
    }
    // no cosine is enough at 0.9: the three shared peaks still support (2 by default); at 4 they do not
    let strict = run(&[
        ("cos_min".into(), Value::Num(0.9)),
        ("shared_min".into(), Value::Num(4.0)),
    ]);
    assert_eq!(signs(&strict, 2)[0], pair("against", "little_in_common"));
    let shared = run(&[("cos_min".into(), Value::Num(0.9))]);
    assert_eq!(signs(&shared, 2)[0], pair("supports", "shared_peaks"));
    // a margin wider than the shifts leaves the RT pillar without a side
    let wide = run(&[
        text_param("phase", "reversed"),
        ("rt_margin".into(), Value::Num(2.0)),
    ]);
    assert_eq!(signs(&wide, 2)[1], pair("no_data", "within_margin"));
}

#[test]
fn the_same_inputs_give_the_same_bytes_and_a_file_without_blocks_is_refused() {
    let file = with_interp(&table());
    let s = samples();
    let a = pillars_text(&[], "series.mzfeat", &file, Some(&s), RULES).unwrap();
    assert_eq!(
        a,
        pillars_text(&[], "series.mzfeat", &file, Some(&s), RULES).unwrap()
    );
    let plain = table();
    let e = pillars_text(&[], "t.mzfeat", &plain, Some(&s), RULES).unwrap_err();
    assert_eq!(e.key, "error.rete.noInterp");
    let bad = pillars_text(
        &[("condition".into(), Value::Str("nowhere".into()))],
        "t.mzfeat",
        &file,
        Some(&s),
        RULES,
    )
    .unwrap_err();
    assert_eq!(bad.key, "err.compare.param");
}

#[test]
fn without_a_blank_level_the_pseudocount_is_the_smallest_detected_value() {
    let v = run(&[]);
    let origin = |v: &Value| {
        v.get("params")
            .unwrap()
            .get("pseudocount_origin")
            .and_then(Value::str)
            .unwrap()
            .to_string()
    };
    assert_eq!(origin(&v), "blanks");
    let none = run_on(&table_with_blank(Some(0.0)), &[]);
    assert_eq!(origin(&none), "detected");
    let pc = none
        .get("params")
        .unwrap()
        .get("pseudocount")
        .and_then(Value::f64);
    assert_eq!(pc, Some(1e5), "the smallest detected value of the series");
    assert_eq!(
        signs(&none, 2)[2],
        pair("supports", "rises_as_parent_decays")
    );
}

fn text_param(k: &str, v: &str) -> (String, Value) {
    (k.to_string(), Value::Str(v.to_string()))
}

#[test]
fn the_phase_of_the_column_decides_what_a_later_or_earlier_product_means() {
    let rt_of = |v: &Value, id| signs(v, id)[1].clone();
    // reversed phase, set: +O earlier = more polar = what the rule says; +2O later = less polar = against
    let rp = run(&[text_param("phase", "reversed")]);
    assert_eq!(rt_of(&rp, 2), pair("supports", "same_side"));
    assert_eq!(rt_of(&rp, 3), pair("against", "other_side"));
    // HILIC: the same RTs read the other way
    let hilic = run(&[text_param("phase", "hilic")]);
    assert_eq!(rt_of(&hilic, 2), pair("against", "other_side"));
    assert_eq!(rt_of(&hilic, 3), pair("supports", "same_side"));
    // the column text names it with phase auto, and the report says where the phase came from
    let by_column = run(&[text_param("column", "Acquity BEH Amide")]);
    assert_eq!(rt_of(&by_column, 2), pair("against", "other_side"));
    let lc = by_column.get("params").unwrap().get("lc").unwrap();
    assert_eq!(lc.get("phase").and_then(Value::str), Some("hilic"));
    assert_eq!(lc.get("source").and_then(Value::str), Some("column"));
    // a mechanism with no order by polarity, or an unknown one, judges no product by its RT
    for (phase, why) in [
        ("other", "phase_not_polarity"),
        ("unknown", "phase_unknown"),
    ] {
        let v = run(&[text_param("phase", phase)]);
        for id in [2, 3, 4] {
            assert_eq!(rt_of(&v, id), pair("no_data", why), "{phase} row {id}");
        }
    }
    // a gradient that does not fit the column is noted, never an error
    let odd = run(&[
        text_param("column", "BEH C18"),
        text_param("lc_gradient", "0:95;10:40"),
    ]);
    let notes = odd
        .get("params")
        .unwrap()
        .get("lc")
        .unwrap()
        .get("notes")
        .unwrap()
        .arr();
    assert!(notes
        .iter()
        .any(|n| n.str() == Some("gradient_falls_for_reversed")));
    // nothing said: the phase is unknown, no row is judged by its RT, and the choice is logged
    let said_nothing = run(&[]);
    for id in [2, 3, 4] {
        assert_eq!(rt_of(&said_nothing, id), pair("no_data", "phase_unknown"));
    }
    let lc = said_nothing.get("params").unwrap().get("lc").unwrap();
    assert_eq!(lc.get("phase").and_then(Value::str), Some("unknown"));
    assert_eq!(lc.get("source").and_then(Value::str), Some("unsaid"));
    let keys: Vec<&str> = said_nothing
        .get("choices")
        .unwrap()
        .arr()
        .iter()
        .filter_map(|c| c.get("key").and_then(Value::str))
        .collect();
    assert!(keys.contains(&"phase"));
    let set = rp;
    let keys: Vec<&str> = set
        .get("choices")
        .unwrap()
        .arr()
        .iter()
        .filter_map(|c| c.get("key").and_then(Value::str))
        .collect();
    assert!(!keys.contains(&"phase"));
}

/// One interpreted row (the +2O row of the table, 6.0 min against a parent at 5.0) whose change of formula has no rule, with the predicted logP of its structure.
fn with_structure(bytes: &[u8], logp: f64) -> Vec<u8> {
    structure_rows(bytes, logp, "")
}

/// The same row, with `parent` written in the row as `interp/1` does (the text `,"parent":{...}` or nothing).
fn structure_rows(bytes: &[u8], logp: f64, parent: &str) -> Vec<u8> {
    let s = format!(
        "{{\"id\":3{parent},\"change\":{{\"delta\":\"+C7\",\"neutral_formula\":\"x\",\"ion_formula\":\"C20H25N4O3S\",\"ppm\":0.3,\"source\":\"rule\",\"smiles\":\"CCO\",\"logp_pred\":{logp},\"alternatives\":[]}},\"ms2\":{{\"scans\":[]}},\"vs_parent\":null,\"hidden\":null}}"
    );
    let meta = "{\"version\":1,\"parent\":{\"ion_formula\":\"C13H25N4O3S\",\"mz\":317.1642}}";
    let mut out = Vec::new();
    append(
        &mut Slice(bytes),
        bytes.len() as u64,
        &mut out,
        meta,
        &[(3, s)],
    )
    .unwrap();
    out
}

#[test]
fn a_row_without_a_rule_is_read_by_the_change_of_its_calculated_logp() {
    let rt = |logp: f64, params: &[(String, Value)]| {
        let file = with_structure(&table(), logp);
        let s = samples();
        let v = parse(
            pillars_text(params, "x.mzfeat", &file, Some(&s), RULES)
                .unwrap()
                .as_bytes(),
        )
        .unwrap();
        v.get("rows").unwrap().arr()[0].get("rt").unwrap().clone()
    };
    let parent = ("parent_logp".to_string(), Value::Num(1.0));
    let rev = text_param("phase", "reversed");
    // 1 min later in reversed phase and a higher logP: both say less polar
    let p = rt(2.5, &[parent.clone(), rev.clone()]);
    assert_eq!(p.get("sign").and_then(Value::str), Some("supports"));
    assert_eq!(p.get("expected_from").and_then(Value::str), Some("logp"));
    assert_eq!(p.get("delta_logp").and_then(Value::f64), Some(1.5));
    // the same row in HILIC is later, so it should be more polar: the higher logP is against it
    let h = rt(2.5, &[parent.clone(), text_param("phase", "hilic")]);
    assert_eq!(h.get("sign").and_then(Value::str), Some("against"));
    // a change of logP within the margin gives no side; without a parent logP nothing is read
    assert_eq!(
        rt(1.1, &[parent, rev.clone()])
            .get("reason")
            .and_then(Value::str),
        Some("no_rule")
    );
    assert_eq!(
        rt(2.5, &[rev]).get("reason").and_then(Value::str),
        Some("no_rule")
    );
    let u = rt(
        2.5,
        &[
            ("parent_logp".to_string(), Value::Num(1.0)),
            text_param("phase", "unknown"),
        ],
    );
    assert_eq!(u.get("reason").and_then(Value::str), Some("phase_unknown"));
}

#[test]
fn the_logp_of_the_parent_comes_from_its_structure_unless_one_is_typed() {
    let run = |params: &[(String, Value)]| {
        let file = structure_rows(
            &table(),
            2.5,
            ",\"parent\":{\"smiles\":\"CCO\",\"logp_pred\":1.0}",
        );
        parse(
            pillars_text(params, "x.mzfeat", &file, Some(&samples()), RULES)
                .unwrap()
                .as_bytes(),
        )
        .unwrap()
    };
    let rev = text_param("phase", "reversed");
    let own = run(std::slice::from_ref(&rev));
    let rt = own.get("rows").unwrap().arr()[0].get("rt").unwrap().clone();
    assert_eq!(rt.get("expected_from").and_then(Value::str), Some("logp"));
    assert_eq!(rt.get("delta_logp").and_then(Value::f64), Some(1.5));
    let said = own
        .get("choices")
        .unwrap()
        .arr()
        .iter()
        .any(|c| c.get("key").and_then(Value::str) == Some("parent_logp"));
    assert!(said, "the report says the logP came from the structure");
    // a typed value wins and is not listed as a choice of the engine
    let typed = run(&[rev, ("parent_logp".to_string(), Value::Num(2.0))]);
    let rt = typed.get("rows").unwrap().arr()[0]
        .get("rt")
        .unwrap()
        .clone();
    assert_eq!(rt.get("delta_logp").and_then(Value::f64), Some(0.5));
    assert!(!typed
        .get("choices")
        .unwrap()
        .arr()
        .iter()
        .any(|c| c.get("key").and_then(Value::str) == Some("parent_logp")));
}
