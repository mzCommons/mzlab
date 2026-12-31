//! Tests of the table of the results on invented rows: the columns, what each file of the run adds, the filters and both formats.

use super::*;
use crate::aligned::{Aligned, CELL_ABSENT, CELL_DETECTED};
use crate::recipe::Recipe;
use crate::samples::propose;
use crate::store::{write_table, Origin};

fn table() -> Vec<u8> {
    table_at(216.1)
}

/// The same table with the m/z of the product (the second row) where the test wants it.
fn table_at(product: f64) -> Vec<u8> {
    let mut t = Aligned::with_capacity(2, 3);
    for (mz, rt, a, b) in [
        (200.1, 5.0, 1000.0, 500.0),
        (product, 3.0, 0.0, 300.0),
        (150.0, 8.0, 40.0, 40.0),
    ] {
        t.mz.push(mz);
        t.rt.push(rt);
        for v in [a, b] {
            t.area.push(v);
            t.height.push((v / 10.0) as f32);
            t.apex_rt.push(rt as f32);
            t.width.push(0.1);
            t.state
                .push(if v > 0.0 { CELL_DETECTED } else { CELL_ABSENT });
        }
    }
    let origin = Origin {
        inputs: ["zero.mzML", "ten.mzML"]
            .map(|n| (n.to_string(), String::new()))
            .to_vec(),
        ..Origin::default()
    };
    write_table(&t, &Recipe::default(), &origin)
}

const DIG: &str = r#"{"parent_ok":true,"rows":[
{"table_row":0,"ref_rt":5.0,"label":"parent","name":"Drug","formula":"C10H12O","steps":0},
{"table_row":1,"ref_rt":3.0,"label":"likely","tp_name":"TP 216","formula":"C10H12O2","steps":1,"net_change":"+O"}]}"#;
const BKG: &str = r#"{"schema":"background/1","rows":[{"mz":150.0,"rt":8.0,"bg_ion":"PEG n=3 [M+H]+","bg_level":"2+"}]}"#;

fn made(request: &str, format: &str) -> Vec<u8> {
    made_with(request, format, &[])
}

fn made_with(request: &str, format: &str, more: &[(&str, &str)]) -> Vec<u8> {
    made_all(table(), DIG, request, format, more)
}

fn made_from(table: Vec<u8>, dig: &str, request: &str, format: &str) -> Vec<u8> {
    made_all(table, dig, request, format, &[])
}

fn made_all(
    table: Vec<u8>,
    dig: &str,
    request: &str,
    format: &str,
    more: &[(&str, &str)],
) -> Vec<u8> {
    let samples = propose(&["zero.mzML", "ten.mzML"].map(|n| (n.to_string(), String::new())));
    let mut files = vec![("dig.json", dig), ("bkg.json", BKG)];
    files.extend_from_slice(more);
    let input = Inputs {
        table: &table,
        samples: &samples,
        parent: r#"{"name":"Drug","formula":"C10H12O"}"#,
        files: &files,
    };
    build(&input, request, format).expect("table")
}

fn csv(request: &str) -> Vec<Vec<String>> {
    csv_with(request, &[])
}

fn csv_with(request: &str, more: &[(&str, &str)]) -> Vec<Vec<String>> {
    String::from_utf8(made_with(request, "csv", more))
        .unwrap()
        .lines()
        .map(|l| l.split(',').map(String::from).collect())
        .collect()
}

fn column(rows: &[Vec<String>], name: &str) -> Vec<String> {
    let at = rows[0].iter().position(|h| h == name).expect(name);
    rows[1..].iter().map(|r| r[at].clone()).collect()
}

#[test]
fn every_row_has_what_the_run_says_and_every_file() {
    let t = csv("");
    assert!(t.iter().all(|r| r.len() == t[0].len()));
    assert_eq!(column(&t, "name"), ["Drug", "TP 216", ""]);
    assert_eq!(column(&t, "role"), ["parent", "product", ""]);
    assert_eq!(column(&t, "formula_status"), ["proposed", "tentative", ""]);
    assert_eq!(column(&t, "delta_mz_parent"), ["0", "16", "-50.1"]);
    // a leading sign is quoted as in every CSV of mzLab, so a spreadsheet does not read it as a formula
    assert_eq!(column(&t, "reaction"), ["", "'+O", ""]);
    assert_eq!(column(&t, "contaminant")[2], "PEG n=3 [M+H]+");
    assert_eq!(column(&t, "datafile:zero:area"), ["1000", "", "40"]);
    assert_eq!(column(&t, "datafile:ten:height"), ["50", "30", "4"]);
    assert_eq!(
        column(&t, "datafile:zero:feature_state"),
        ["DETECTED", "ABSENT", "DETECTED"]
    );
    assert_eq!(column(&t, "max_area"), ["1000", "300", "40"]);
}

#[test]
fn the_location_of_each_product_goes_out_with_its_tier_and_its_rules() {
    const HYP: &str = r#"{"schema":"tp-hypotheses/1","rows":{"1":{"tier":"answer","zone":[2,3]},
"2":{"tier":"hypothesis","ordered":true,"zones":[{"rank":1,"atoms":[0]},{"rank":1,"atoms":[4,5]},{"rank":3,"atoms":[7]}],"more":0,"rules":["hydroxylation"]}}}"#;
    let t = csv_with("", &[("tp-hypotheses.json", HYP)]);
    assert_eq!(column(&t, "location_tier"), ["answer", "hypothesis", ""]);
    assert_eq!(column(&t, "location_atoms"), ["3 4", "1 / 5 6", ""]);
    assert_eq!(column(&t, "reaction_rules"), ["", "hydroxylation", ""]);
}

#[test]
fn the_detail_of_each_product_goes_out_with_its_level_and_where_the_change_is() {
    const EVID: &str = r#"{"schema":"tp-evidence/1","parent_row":3,"rows":[
{"id":1,"structure":{"status":"computed","level":"hypothesis","parent_ms2":true,"detail":{"level":"hypothesis","reason":"nothing_separates"},"where":{"stays":[0,1],"changes":[4],"lost":"CH2"}}},
{"id":2,"structure":{"status":"not_computed","why":"unit"}},
{"id":3,"structure":null}]}"#;
    let t = csv_with("", &[("evidence.json", EVID)]);
    assert_eq!(
        column(&t, "detail_level"),
        ["hypothesis", "not_computed", ""]
    );
    assert_eq!(
        column(&t, "detail_reason"),
        ["nothing_separates", "unit", ""]
    );
    assert_eq!(column(&t, "where_stays"), ["1 2", "", ""]);
    assert_eq!(column(&t, "where_changes"), ["5", "", ""]);
    assert_eq!(column(&t, "where_lost"), ["CH2", "", ""]);
    // a run without the key reads as not computed: every cell empty, never "none"
    assert_eq!(column(&csv_with("", &[]), "detail_level"), ["", "", ""]);
}

#[test]
fn filters_keep_the_rows_that_pass_them_all() {
    let ids = |request: &str| column(&csv(request), "id");
    assert_eq!(ids(r#"{"filter":{"mz_min":180,"mz_max":210}}"#), ["1"]);
    assert_eq!(ids(r#"{"filter":{"rt_max":6,"area_min":400}}"#), ["1"]);
    assert_eq!(ids(r#"{"filter":{"tp":true}}"#), ["1", "2"]);
    assert_eq!(ids(r#"{"filter":{"text":"peg"}}"#), ["3"]);
    assert_eq!(ids(r#"{"filter":{"text":"216"}}"#), ["2"]);
    assert_eq!(ids(r#"{"filter":{"ms2":true}}"#), Vec::<String>::new());
    assert_eq!(ids(r#"{"ids":[3,1],"filter":{"area_min":100}}"#), ["1"]);
    // an empty selection is no row, never the whole table
    assert_eq!(ids(r#"{"ids":[]}"#), Vec::<String>::new());
    assert_eq!(csv(r#"{"ids":[]}"#).len(), 1);
    assert_eq!(ids(r#"{}"#), ["1", "2", "3"]);
    let answer = String::from_utf8(made(r#"{"filter":{"tp":true}}"#, "ids")).unwrap();
    assert_eq!(
        answer,
        r#"{"schema":"flow-results/1","total":3,"ids":[1,2]}"#
    );
}

#[test]
fn the_workbook_holds_the_same_table() {
    let book = made("", "xlsx");
    assert!(book.starts_with(b"PK"));
    let text = String::from_utf8_lossy(&book).into_owned();
    assert!(text.contains("datafile:ten:area") && text.contains("Compounds"));
}

#[test]
fn a_run_without_a_sample_sheet_still_heads_every_column() {
    let table = table();
    let files = [("dig.json", DIG)];
    let input = Inputs {
        table: &table,
        samples: &[],
        parent: "",
        files: &files,
    };
    let text = String::from_utf8(build(&input, "", "csv").expect("table")).unwrap();
    let widths: Vec<usize> = text.lines().map(|l| l.split(',').count()).collect();
    assert!(widths.iter().all(|&w| w == widths[0]), "{widths:?}");
    assert!(text.contains("datafile:zero:area") && text.contains("datafile:ten:feature_state"));
}

#[test]
fn a_difference_has_the_decimals_of_its_resolution() {
    let delta = |dig: &str| {
        let text = String::from_utf8(made_from(table_at(216.0449), dig, "", "csv")).unwrap();
        let rows: Vec<Vec<&str>> = text.lines().map(|l| l.split(',').collect()).collect();
        let at = rows[0]
            .iter()
            .position(|h| *h == "delta_mz_parent")
            .unwrap();
        rows[2][at].to_string()
    };
    // the Dig of a unit-resolution series is there: one decimal, as the m/z of the table
    assert_eq!(delta(DIG), "15.9");
}
