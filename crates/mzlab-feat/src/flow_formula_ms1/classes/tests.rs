//! Invented MS1 candidates and two samples. The feature order differs
//! between files so a positional join gives the wrong answer.

use super::*;
use crate::flow_formula_ms1::ms1_join;
use serde_json::json;

const HEAD: &str = "id,mz,rt,datafile:first:area,datafile:second:area\n";

fn hit(id: &str, formula: &str, dbe: f64) -> String {
    json!({"id":id,"result":{"chosen":0,"candidates":[{"formula":formula,"neutral":null,"rdb":dbe}]}}).to_string()
}

#[test]
fn measured_rows_are_counted_per_sample_without_choosing_a_top_hit() {
    let table = format!("{HEAD}x,42,1,1,2\ny,61,2,3,\nz,72,3,5,0\na,83,4,7,9\nb,94,5,,8\n");
    let formulas = ms1_join(&[
        hit("z", "C2H5NO2", 1.0),
        hit("y", "C2H4O2", 1.0),
        json!({"id":"a","result":{"chosen":0,"candidates":[{"formula":"CH2O"},{"formula":"CH4"}]}}).to_string(),
        json!({"id":"b","result":{"chosen":null,"candidates":[]}}).to_string(),
        json!({"id":"x","result":{"chosen":0,"candidates":[{"formula":"C2H7O","neutral":"C2H6O","rdb":0}]}}).to_string(),
    ]);
    let report = summarize(table.as_bytes(), formulas.as_bytes(), &Limits::default()).unwrap();
    let (id, Assignment::Assigned(x)) = &report.rows[0] else {
        panic!()
    };
    assert_eq!(id, "x");
    assert_eq!(x.formula, "C2H6O");
    assert_eq!(x.dbe, 0.0);
    assert_eq!(x.carbon_oxidation, Some(-2.0));
    let Assignment::Assigned(z) = &report.rows[2].1 else {
        panic!()
    };
    assert_eq!(z.carbon_oxidation, None);
    assert_eq!(z.dbe, 1.0);
    let a = &report.samples[0];
    let b = &report.samples[1];
    assert_eq!((a.name.as_str(), a.missing, a.ambiguous), ("first", 0, 1));
    assert_eq!((b.name.as_str(), b.missing, b.ambiguous), ("second", 1, 1));
    let cho = &a.classes["CHO"];
    assert_eq!((cho.count, cho.area), (2, 4.0));
    assert_eq!((cho.mean_oc, cho.mean_hc), (Some(0.875), Some(2.25)));
    let cho = &b.classes["CHO"];
    assert_eq!((cho.count, cho.area), (1, 2.0));
    assert_eq!((cho.mean_oc, cho.mean_hc), (Some(0.5), Some(3.0)));
    let chon = &b.classes["CHON"];
    assert_eq!((chon.count, chon.area, chon.mean_hc), (1, 0.0, None));
}

#[test]
fn sulfur_isotopes_and_no_carbon() {
    let table = format!("{HEAD}1,42,1,1,\n2,61,2,1,\n3,72,3,1,\n");
    let formulas = ms1_join(&[
        hit("1", "[13C]H4OS", 0.0),
        hit("2", "C2H5NO2S", 1.0),
        hit("3", "H2O", 0.0),
    ]);
    let report = summarize(table.as_bytes(), formulas.as_bytes(), &Limits::default()).unwrap();
    let totals = &report.samples[0].classes;
    assert_eq!(totals["CHOS"].mean_hc, Some(4.0));
    assert_eq!(totals["CHONS"].mean_oc, Some(1.0));
    assert_eq!(totals["HO"].mean_hc, None);
    assert!(report.samples[1].classes.is_empty());
}

#[test]
fn refuse_duplicate_ids_unmatched_tables_or_invalid_areas() {
    let table = format!("{HEAD}x,42,1,1,\n");
    let x = hit("x", "CH4", 0.0);
    assert!(summarize(
        table.as_bytes(),
        ms1_join(&[x.clone(), x.clone()]).as_bytes(),
        &Limits::default()
    )
    .is_err());
    let formulas = ms1_join(&[x]);
    assert!(summarize(
        table.replace("x,", "y,").as_bytes(),
        formulas.as_bytes(),
        &Limits::default()
    )
    .is_err());
    for bad in ["NaN", "-1", "bad"] {
        let table = format!("{HEAD}x,42,1,{bad},\n");
        assert_eq!(
            summarize(table.as_bytes(), formulas.as_bytes(), &Limits::default())
                .unwrap_err()
                .key,
            "error.badCsv"
        );
    }
}

#[test]
fn ten_thousand_rows() {
    use std::fmt::Write;
    let mut table = HEAD.to_string();
    let formulas = ms1_join(
        &(0..10_000)
            .map(|n| {
                writeln!(table, "{n},42,1,2,").unwrap();
                hit(&n.to_string(), "C2H4O2", 1.0)
            })
            .collect::<Vec<_>>(),
    );
    let report = summarize(table.as_bytes(), formulas.as_bytes(), &Limits::default()).unwrap();
    assert_eq!(report.rows.len(), 10_000);
    let cho = &report.samples[0].classes["CHO"];
    assert_eq!((cho.count, cho.area), (10_000, 20_000.0));
}

#[test]
fn display_limit_does_not_turn_a_search_with_alternatives_into_one_assignment() {
    use crate::flow_formula_ms1::{row_text, Opts};
    use mzlab_core::isoscore::fine_pattern;
    use mzlab_core::mzml::{Run, Spectrum};

    let ion = vec![
        ("C".into(), 12),
        ("H".into(), 15),
        ("N".into(), 2),
        ("O".into(), 4),
        ("S".into(), 2),
    ];
    let mz = fine_pattern(&ion, 1, 0.001).unwrap()[0].mz;
    let mut run = Run::default();
    run.spectra.push(Spectrum {
        index: 0,
        id: "scan=1".into(),
        level: 1,
        rt: 1.0,
        polarity: 1,
        profile: false,
        filter: String::new(),
        precursor: None,
        mz: vec![mz],
        intensity: vec![1000.0],
        wide: None,
    });
    let text = format!("id,mz,rt,datafile:a:area\nx,{mz},1,1000\n");
    let table = read_table(text.as_bytes()).unwrap();
    let check = |max_results, elements: &str| {
        let o = Opts {
            z: Some(1),
            tol_ppm: 50.0,
            max_results,
            elements: Some(elements.into()),
            ..Opts::default()
        };
        let row = row_text(&o, false, (&table, 0), "a", (&run, &[])).unwrap();
        let v = json::parse(row.as_bytes()).unwrap();
        let hits = v.get("result").unwrap().get("candidates").unwrap().arr();
        assert!(!hits.is_empty() && hits.len() <= max_results);
        summarize(
            text.as_bytes(),
            ms1_join(&[row]).as_bytes(),
            &Limits::default(),
        )
        .unwrap()
    };
    let broad = "C:0-30,H:0-60,N:0-6,O:0-10,S:0-3";
    for limit in [50, 1] {
        let report = check(limit, broad);
        assert_eq!(report.samples[0].ambiguous, 1, "limit {limit}");
        assert!(report.samples[0].classes.is_empty());
    }
    let unique = check(1, "C:12-12,H:14-15,N:2-2,O:4-4,S:2-2");
    assert_eq!(unique.samples[0].classes["CHONS"].area, 1000.0);
}

#[test]
fn exports_distinguish_missing_cells_zero_area_and_unresolved_formulas() {
    let table = format!("{HEAD}x,42,1,1,0\ny,61,2,3,\nz,72,3,5,\na,83,4,,8\n");
    let formulas = ms1_join(&[
        hit("y", "C2H4O2", 1.0),
        hit("x", "C2H6O", 0.0),
        json!({"id":"z","result":{"chosen":0,"candidates":[{},{}]}}).to_string(),
        json!({"id":"a","result":{"chosen":null,"candidates":[]}}).to_string(),
    ]);
    let report = summarize(table.as_bytes(), formulas.as_bytes(), &Limits::default()).unwrap();
    assert_eq!(
        report.features_csv(),
        concat!(
            "id,status,formula,class,O/C,H/C,DBE,carbon_oxidation,candidates,mz,rt,datafile:first:area,datafile:second:area\n",
            "x,assigned,C2H6O,CHO,0.5,3,0,-2,1,42,1,1,0\n",
            "y,assigned,C2H4O2,CHO,1,2,1,0,1,61,2,3,\n",
            "z,ambiguous,,,,,,,,72,3,5,\na,missing,,,,,,,,83,4,,8\n"
        )
    );
    assert_eq!(
        report.samples_csv(),
        concat!(
            "sample,status,class,count,area,mean_O/C,mean_H/C,not_unique\n",
            "first,assigned,CHO,2,4,0.875,2.25,0\n",
            "first,ambiguous,,1,,,,\nfirst,missing,,0,,,,\nfirst,outside_limits,,0,,,,\n",
            "second,assigned,CHO,1,0,,,0\n",
            "second,ambiguous,,0,,,,\nsecond,missing,,1,,,,\nsecond,outside_limits,,0,,,,\n"
        )
    );
    let bytes = report.xlsx();
    assert_eq!(bytes, report.xlsx());
    let xml = String::from_utf8_lossy(&bytes);
    assert!(xml.contains(r#"<c r="H2"><v>-2</v></c>"#));
    assert!(xml.contains(r#"<c r="F2"><v>0.875</v></c>"#));
    assert!(xml.contains(r#"<c r="E6"><v>0</v></c>"#));
    assert!(!xml.contains(r#"<c r="F6""#));
}

#[test]
fn exports_keep_untrusted_names_as_text() {
    let mut report = Report {
        rows: vec![("=1+1".into(), Assignment::Missing)],
        cells: vec![vec!["1".into(), "1".into(), "=2".into()]],
        samples: vec![Sample {
            name: "@a,\"b\"".into(),
            ..Sample::default()
        }],
    };
    assert!(report.features_csv().contains("'=1+1,missing"));
    assert!(report
        .samples_csv()
        .contains("\"'@a,\"\"b\"\"\",missing,,0,,,,"));
    let bytes = report.xlsx();
    let xml = String::from_utf8_lossy(&bytes);
    assert!(xml.contains(">=1+1</t>"));
    assert!(!xml.contains("<f>"));
    report.rows.clear();
    report.cells.clear();
    assert_eq!(report.features_csv().lines().count(), 1);
}

#[test]
fn limits_of_the_user_count_a_formula_apart() {
    let table = format!("{HEAD}1,42,1,10,\n2,61,2,20,\n3,72,3,30,\n4,83,4,40,\n");
    let formulas = ms1_join(&[
        hit("1", "C2H6O", 0.0),
        hit("2", "CH2O", 1.0),
        hit("3", "C2H5Cl", 0.0),
        hit("4", "[13C]C2H8O", 0.0),
    ]);
    let limits = |pairs: &[(&str, mzlab_core::json::Value)]| {
        let params: Vec<_> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect();
        summarize(
            table.as_bytes(),
            formulas.as_bytes(),
            &Limits::from_params(&params).unwrap(),
        )
        .unwrap()
    };
    use mzlab_core::json::Value::{Num, Str};
    // CH2O has O/C 1; C2H5Cl holds an element the ranges do not list; the labelled carbon counts as carbon.
    let r = limits(&[
        ("elements", Str("C:1-3,H:0-10,O:0-2".into())),
        ("oc_max", Num(0.6)),
    ]);
    let s = &r.samples[0];
    assert_eq!(s.outside, 2);
    let cho = &s.classes["CHO"];
    assert_eq!((cho.count, cho.area), (2, 50.0));
    assert!((cho.mean_oc.unwrap() - (0.5 * 10.0 + (1.0 / 3.0) * 40.0) / 50.0).abs() < 1e-12);
    assert!(r.samples_csv().contains("first,outside_limits,,2,,,"));
    assert!(r.features_csv().contains("2,outside_limits,CH2O,CHO,"));
    let r = limits(&[("elements", Str("any".into())), ("hc_max", Num(2.8))]);
    assert_eq!(r.samples[0].outside, 1);
    assert!(Limits::from_params(&[("elements".into(), Str("C0-3".into()))]).is_err());
}

#[test]
fn ten_thousand_rows_are_summed() {
    let mut table = String::from(HEAD);
    let mut rows = Vec::new();
    for i in 0..10_000 {
        table.push_str(&format!("{i},42,1,1,\n"));
        rows.push(hit(&i.to_string(), "C2H6O", 0.0));
    }
    let report = summarize(
        table.as_bytes(),
        ms1_join(&rows).as_bytes(),
        &Limits::default(),
    )
    .unwrap();
    assert_eq!(report.samples[0].classes["CHO"].count, 10_000);
}

#[test]
fn the_first_of_several_formulas_counts_only_when_asked_and_says_how_many() {
    let table = format!("{HEAD}x,42,1,1,0\ny,61,2,3,\n");
    let two = json!({"id":"y","n_candidates":4,"result":{"chosen":0,"candidates":[{"formula":"C2H4O2","rdb":1.0},{"formula":"C2H8N2","rdb":0.0}]}});
    let formulas = ms1_join(&[hit("x", "C2H6O", 0.0), two.to_string()]);
    let run = |params: &str| {
        let limits = Limits::from_params(&crate_params(params)).unwrap();
        summarize(table.as_bytes(), formulas.as_bytes(), &limits).unwrap()
    };
    let off = run("false");
    assert_eq!(off.samples[0].ambiguous, 1);
    assert_eq!(off.samples[0].classes["CHO"].not_unique, 0);
    let on = run("true");
    assert_eq!(on.samples[0].ambiguous, 0);
    let cho = &on.samples[0].classes["CHO"];
    assert_eq!((cho.count, cho.not_unique, cho.area), (2, 1, 4.0));
    assert!(on
        .features_csv()
        .contains("y,first_of_several,C2H4O2,CHO,1,2,1,0,4,61,"));
    assert!(on
        .features_csv()
        .contains("x,assigned,C2H6O,CHO,0.5,3,0,-2,1,42,"));
}

fn crate_params(count_first: &str) -> Vec<(String, mzlab_core::json::Value)> {
    vec![(
        "count_first".into(),
        mzlab_core::json::Value::Bool(count_first == "true"),
    )]
}
