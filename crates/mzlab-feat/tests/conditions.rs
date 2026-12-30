//! `table.conditions@1` (`conditions/1`) on an invented study without times: a control, a blank and five conditions. A product of one condition, one of three,
//! one the control already has, a cell nobody measured and a file without a scale stay apart; the controls of a condition win over the shared ones.

use mzlab_core::json::{parse, Value};
use mzlab_core::samples::{to_json, Sample};
use mzlab_feat::flow_conditions::{conditions_csv, conditions_text};
use mzlab_feat::recipe::Recipe;
use mzlab_feat::store::{write_table, Origin};
use mzlab_feat::table::{Aligned, CELL_ABSENT, CELL_DETECTED, CELL_FILLED, CELL_NA};

/// name, kind, series
type File = (&'static str, &'static str, &'static str);
const FILES: [File; 9] = [
    ("ctrl", "dark", ""),
    ("blk", "blank", ""),
    ("acid_1", "sample", "acid"),
    ("acid_2", "sample", "acid"),
    ("base_1", "sample", "base"),
    ("oxid_1", "sample", "oxid"),
    ("heat_1", "sample", "heat"),
    ("light_1", "sample", "light"),
    ("light_2", "sample", "light"),
];

const D: u8 = CELL_DETECTED;
const A: u8 = CELL_ABSENT;
const F: u8 = CELL_FILLED;
const N: u8 = CELL_NA;

fn table(files: &[File], rows: &[(Vec<f64>, Vec<u8>)]) -> Vec<u8> {
    let mut t = Aligned::with_capacity(files.len(), rows.len());
    for (i, (areas, states)) in rows.iter().enumerate() {
        t.mz.push(200.0 + i as f64);
        t.rt.push(3.0 + i as f64);
        for (&a, &s) in areas.iter().zip(states) {
            t.area.push(a);
            t.height.push((a / 10.0) as f32);
            t.apex_rt.push(3.0);
            t.width.push(0.1);
            t.state.push(s);
        }
    }
    let inputs = files.iter().map(|f| (f.0.to_string(), String::new()));
    let origin = Origin {
        inputs: inputs.collect(),
        ..Origin::default()
    };
    write_table(&t, &Recipe::default(), &origin)
}

fn samples(files: &[File]) -> Vec<u8> {
    let all = files.iter().enumerate().map(|(i, (name, kind, series))| {
        let mut s = Sample::new(name, "", i as u32 + 1);
        s.kind = kind.to_string();
        s.series = series.to_string();
        s
    });
    to_json(&all.collect::<Vec<_>>()).into_bytes()
}

fn study() -> Vec<(Vec<f64>, Vec<u8>)> {
    let z = 0.0;
    vec![
        // only in acid
        (
            vec![z, z, 9e4, 7e4, z, z, z, z, z],
            vec![A, A, D, D, A, A, A, A, A],
        ),
        // in three conditions; the filled cell of heat is no find
        (
            vec![z, z, 5e4, 5e4, 6e4, z, 2e3, 8e4, 8e4],
            vec![A, A, D, D, D, A, F, D, D],
        ),
        // the control has it: acid is under 3 x, oxid is over
        (
            vec![4e4, z, 5e4, 5e4, z, 4e5, z, z, z],
            vec![D, A, D, D, A, D, A, A, A],
        ),
        // nobody measured the controls, nor heat
        (
            vec![z, z, 5e4, 5e4, z, z, z, z, z],
            vec![N, N, D, D, A, A, N, A, A],
        ),
        // found in one replicate of two of light, in none of acid
        (
            vec![z, z, 1e3, 1e3, z, z, z, 9e4, z],
            vec![A, A, F, F, A, A, A, D, A],
        ),
    ]
}

fn run(p: &[(&str, Value)], files: &[File], rows: &[(Vec<f64>, Vec<u8>)], with: bool) -> Value {
    let params: Vec<(String, Value)> = p.iter().map(|(k, v)| (k.to_string(), v.clone())).collect();
    let (t, s) = (table(files, rows), samples(files));
    let go = || conditions_text(&params, "invented.mzfeat", &t, with.then_some(&s[..])).unwrap();
    let text = go();
    assert_eq!(text, go(), "same bytes on every run");
    parse(text.as_bytes()).unwrap()
}

fn say(s: &str) -> Value {
    Value::Str(s.into())
}

/// The states of one row, by the names of the conditions.
fn states(doc: &Value, row: usize) -> Vec<String> {
    let names = doc.get("conditions").unwrap().arr();
    let cells = doc.get("rows").unwrap().arr()[row].get("cells").unwrap();
    let word = |v: &Value, k: &str| v.get(k).and_then(Value::str).unwrap().to_string();
    let both = names.iter().zip(cells.arr());
    both.map(|(n, c)| format!("{}:{}", word(n, "name"), word(c, "state")))
        .collect()
}

fn only(doc: &Value) -> Vec<Option<bool>> {
    let rows = doc.get("rows").unwrap().arr();
    rows.iter()
        .map(|r| r.get("treated_only").and_then(Value::bool))
        .collect()
}

#[test]
fn a_study_without_times_says_where_each_row_is() {
    let doc = run(&[], &FILES, &study(), true);
    assert_eq!(
        states(&doc, 0),
        [
            "acid:treated_only",
            "base:absent",
            "oxid:absent",
            "heat:absent",
            "light:absent"
        ]
    );
    assert_eq!(
        states(&doc, 1),
        [
            "acid:treated_only",
            "base:treated_only",
            "oxid:absent",
            "heat:absent",
            "light:treated_only"
        ]
    );
    assert_eq!(
        states(&doc, 2),
        [
            "acid:in_control",
            "base:absent",
            "oxid:treated_only",
            "heat:absent",
            "light:absent"
        ]
    );
    assert_eq!(
        states(&doc, 3),
        [
            "acid:control_not_measured",
            "base:absent",
            "oxid:absent",
            "heat:not_measured",
            "light:absent"
        ]
    );
    assert_eq!(states(&doc, 4)[0], "acid:absent");
    assert_eq!(states(&doc, 4)[4], "light:treated_only");
    let want = [true, true, true, false, true].map(Some);
    assert_eq!(only(&doc), want);
    let cell = &doc.get("rows").unwrap().arr()[2]
        .get("cells")
        .unwrap()
        .arr()[0];
    assert_eq!(cell.get("ratio").and_then(Value::f64), Some(1.25));
    assert_eq!(doc.get("treated_only").and_then(Value::f64), Some(4.0));
}

#[test]
fn no_control_means_no_verdict() {
    let files = &FILES[2..];
    let rows: Vec<_> = study()
        .into_iter()
        .map(|(a, s)| (a[2..].to_vec(), s[2..].to_vec()))
        .collect();
    let doc = run(&[], files, &rows, true);
    assert_eq!(states(&doc, 0)[0], "acid:present");
    assert!(only(&doc).iter().all(Option::is_none));
    assert!(doc.get("treated_only").unwrap().is_null());
}

#[test]
fn every_material_has_its_own_controls_and_all_of_them_count() {
    const TWO: [File; 7] = [
        ("XA_dark", "dark", ""),
        ("XA_plain", "sample", ""),
        ("XA_dose", "sample", ""),
        ("XB_dark", "dark", ""),
        ("XB_plain", "sample", ""),
        ("XB_dose", "sample", ""),
        ("blk", "blank", ""),
    ];
    let z = 0.0;
    let rows = vec![
        // in the dark of XB only: XA keeps it, XB does not
        (vec![z, z, 9e4, 8e4, z, 9e4, z], vec![A, A, D, D, A, D, A]),
        // light alone makes it in XA
        (vec![z, 9e4, 9e4, z, z, 9e4, z], vec![A, D, D, A, A, D, A]),
        // the blank belongs to both
        (vec![z, z, 9e4, z, z, 9e4, 9e4], vec![A, A, D, A, A, D, D]),
    ];
    let p = [
        ("conditions", say("XA=XA_*;XB=xb_*.mzML")),
        ("controls", say("*_plain")),
        ("proposed", Value::Bool(true)),
    ];
    let doc = run(&p, &TWO, &rows, true);
    assert_eq!(states(&doc, 0), ["XA:treated_only", "XB:in_control"]);
    assert_eq!(states(&doc, 1), ["XA:in_control", "XB:treated_only"]);
    assert_eq!(states(&doc, 2), ["XA:in_control", "XB:in_control"]);
    let said = doc.get("params").unwrap().get("proposed");
    assert_eq!(said.and_then(Value::bool), Some(true));
    // a file in no condition is named, never read in silence
    let doc = run(&[("conditions", say("XA=XA_*"))], &TWO, &rows, true);
    let left = doc.get("choices").unwrap().arr();
    let left = left
        .iter()
        .find(|c| c.get("key").and_then(Value::str) == Some("no_condition"));
    assert_eq!(left.unwrap().get("value").unwrap().arr().len(), 2);
}

#[test]
fn a_file_without_a_scale_is_left_out_and_named() {
    let mut rows = study();
    for (a, _) in &mut rows {
        a[7] = f64::NAN;
    }
    rows[4].0[8] = 9e4;
    rows[4].1[8] = D;
    let doc = run(&[], &FILES, &rows, true);
    let light = &doc.get("conditions").unwrap().arr()[4];
    assert_eq!(light.get("treated").unwrap().arr().len(), 1);
    assert_eq!(states(&doc, 4)[4], "light:treated_only");
    let named = doc.get("choices").unwrap().arr().iter().any(|c| {
        c.get("key").and_then(Value::str) == Some("file_left_out")
            && c.get("value").and_then(Value::str) == Some("light_1")
    });
    assert!(named);
}

#[test]
fn a_wrong_parameter_says_so() {
    let (t, s) = (table(&FILES, &study()), samples(&FILES));
    let key = |k: &str, v: Value| {
        let p = [(k.to_string(), v)];
        conditions_text(&p, "t", &t, Some(&s)).unwrap_err().key
    };
    assert_eq!(key("factor", Value::Num(0.0)), "err.compare.param");
    assert_eq!(key("conditions", say("acid")), "err.compare.param");
    assert_eq!(key("conditions", say("a=nofile*")), "err.compare.selector");
    assert_eq!(key("conditions", say("a=ctrl")), "err.kinclass.noTreated");
}

#[test]
fn the_sheet_has_a_line_for_each_row() {
    let (t, s) = (table(&FILES, &study()), samples(&FILES));
    let sheet = conditions_csv(&conditions_text(&[], "t", &t, Some(&s)).unwrap()).unwrap();
    let lines: Vec<&str> = sheet.lines().collect();
    assert_eq!(lines.len(), 1 + study().len());
    assert!(lines[0].starts_with(
        "id,mz,rt_min,treated_only,n_present,acid:state,acid:mean,acid:ratio,base:state"
    ));
    assert!(lines[1].starts_with("1,200,3,true,1,treated_only,80000,,absent"));
    let wide = lines[0].split(',').count();
    assert!(lines.iter().all(|l| l.split(',').count() == wide));
}
