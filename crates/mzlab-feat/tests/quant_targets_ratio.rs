//! Ion ratios of `quant.targets`: SIM-like ions with invented m/z, a quantifier and two qualifiers of one compound beside a coeluting compound; the
//! reference is the median of the standards, a wrong ratio fails, and a list without ions keeps its bytes.

use mzlab_core::idxread::Index;
use mzlab_core::json::Value;
use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::upload::prepare;
use mzlab_feat::quant_targets::{plan, run, Outcome, HEADER};

mod common_quant;
use common_quant::{mzml, Ion, TARGETS};

const LIST: &str = "id,mz,rt_min,rt_max,role,compound\n\
q1,151,4,6,qualifier,alphazine\n\
main,201,4,6,quantifier,alphazine\n\
q2,251,4,6,qualifier,alphazine\n\
other,301,4,6,,betazine\n";

fn file(main: f64, q1: f64, q2: f64, q2_rt: f64) -> Vec<u8> {
    let ions = [
        Ion(151.0, 5.0, q1, 0.1),
        Ion(201.0, 5.0, main, 0.1),
        Ion(251.0, q2_rt, q2, 0.1),
        Ion(301.0, 5.0, 50_000.0, 0.1),
    ];
    mzml(&ions, 7)
}

fn go(files: &[(&str, Vec<u8>)], list: &str, p: &[(&str, &str)]) -> Outcome {
    let names: Vec<String> = files.iter().map(|f| f.0.to_string()).collect();
    let params: Vec<(String, Value)> = (p.iter())
        .map(|(k, v)| (k.to_string(), Value::Str(v.to_string())))
        .collect();
    let mut open = |k: usize| {
        let (mut src, raw) = (files[k].1.clone(), &files[k].1);
        let p = prepare(&mut src, raw.len() as u64, "x.mzML").unwrap();
        let bytes = build_mzml_to_vec(&p.table, raw, 64 << 20).unwrap().0;
        let n = bytes.len() as u64;
        Index::open(bytes, n)
    };
    run(&mut open, &names, list.as_bytes(), &params).unwrap()
}

fn series() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("std_1.mzML", file(100_000.0, 60_000.0, 30_000.0, 5.0)),
        ("std_2.mzML", file(200_000.0, 120_000.0, 60_000.0, 5.0)),
        // the first qualifier on the ratio, the second 1.33 times it: outside 25 %, inside 40 %
        ("near.mzML", file(150_000.0, 90_000.0, 60_000.0, 5.0)),
        // the second qualifier peaks elsewhere in the window, the first is not there
        ("apart.mzML", file(150_000.0, 0.0, 45_000.0, 5.5)),
    ]
}

/// The five ratio cells of the row `file,id` (the quantifier follows them).
fn cells<'a>(csv: &'a str, file: &str, id: &str) -> Vec<&'a str> {
    let head = format!("{file}.mzML,{id},");
    let line = csv.lines().find(|l| l.starts_with(&head)).unwrap();
    let all: Vec<&str> = line.split(',').collect();
    all[all.len() - 6..all.len() - 1].to_vec()
}

#[test]
fn a_qualifier_is_judged_against_the_standards() {
    let out = go(&series(), LIST, &[("standards", "std*")]);
    let head = format!(
        "{HEADER},ion_ratio,ion_ratio_ref,ion_ratio_tol,ion_ratio_eu,ion_ratio_40,quantifier"
    );
    assert_eq!(out.csv.lines().next(), Some(&*head));
    let get = |f: &str, id: &str| cells(&out.csv, f, id);
    let near = |t: &str, v: f64| (t.parse::<f64>().unwrap() - v).abs() < 0.01 * v;
    let c = get("near", "q1");
    assert!(near(c[0], 0.6) && near(c[1], 0.6), "{c:?}");
    assert_eq!(c[2..], ["0.2", "pass", "pass"]);
    let c = get("near", "q2");
    assert!(near(c[0], 0.4) && near(c[1], 0.3), "{c:?}");
    assert_eq!(c[2..], ["0.25", "fail", "pass"]);
    // no ratio: the quantifier, an ion of no pair, a qualifier with no peak and one whose apex is elsewhere
    for (f, id) in [
        ("near", "main"),
        ("near", "other"),
        ("apart", "q1"),
        ("apart", "q2"),
    ] {
        assert_eq!(get(f, id), [""; 5], "{f} {id}");
    }
    let json = out.json();
    assert!(json.contains(r#""ion_ratio_eu":"fail","ion_ratio_40":"pass""#));
    // a qualifier names its quantifier, also without a ratio
    for (id, q) in [("q1", "main"), ("q2", "main"), ("main", ""), ("other", "")] {
        let head = format!("apart.mzML,{id},");
        let line = out.csv.lines().find(|l| l.starts_with(&head)).unwrap();
        assert_eq!(line.rsplit(',').next(), Some(q), "{id}");
    }
    assert!(json.contains(r#""quantifier":"main""#));
    assert!(out.log.contains(r#""standards":"std*""#));
}

#[test]
fn without_standards_the_ratio_is_written_and_not_judged() {
    let out = go(&series(), LIST, &[]);
    let c = cells(&out.csv, "near", "q1");
    assert!(!c[0].is_empty());
    assert_eq!(c[1..], [""; 4]);
    let out = go(&series(), LIST, &[("standards", "cal*")]);
    assert_eq!(out.warnings, ["warn.quant.targets.noStandard"]);
}

/// A standard of the offset can be the quantifier of its compound without a second role.
#[test]
fn the_only_other_ion_of_the_compound_is_the_quantifier() {
    let list = LIST.replace("quantifier", "standard");
    let marked = go(&series(), LIST, &[("standards", "std*")]);
    let plain = go(&series(), &list, &[("standards", "std*")]);
    assert_eq!(marked.csv, plain.csv);
}

/// The roles alone turn the columns on: a `compound` column in a list of before changes nothing.
#[test]
fn a_list_without_ion_roles_keeps_its_bytes() {
    let named: String = (TARGETS.lines().enumerate())
        .map(|(i, l)| format!("{l},{}\n", if i == 0 { "compound" } else { "alphazine" }))
        .collect();
    let (a, b) = (go(&series(), TARGETS, &[]), go(&series(), &named, &[]));
    assert_eq!((&a.csv, &a.log), (&b.csv, &b.log));
    assert_eq!(a.csv.lines().next(), Some(HEADER));
}

#[test]
fn a_list_that_does_not_say_the_pair_is_refused() {
    let head = "id,mz,rt_min,rt_max,role,compound\n";
    for (rows, detail) in [
        ("a,100,1,2,qualifier,\n", "no_compound"),
        ("a,100,1,2,qualifier,x\n", "no_quantifier x"),
        (
            "a,100,1,2,qualifier,x\nb,101,1,2,,x\nc,102,1,2,,x\n",
            "no_quantifier x",
        ),
        (
            "a,100,1,2,quantifier,x\nb,101,1,2,quantifier,x\n",
            "two_quantifiers x",
        ),
    ] {
        let list = format!("{head}{rows}");
        let e = plan(&["a.mzML".to_string()], list.as_bytes(), &[]).unwrap_err();
        assert_eq!(e.key, "err.quant.targets.table");
        assert!(e.params.iter().any(|p| p.1 == detail), "{:?}", e.params);
    }
}
