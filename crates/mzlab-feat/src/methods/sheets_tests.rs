//! `report.methods_sheet@1` on a hand-written `run-report/2`: where the value of each parameter comes from, the roles joined from the sample
//! list, and the parts of the workbook.

use super::*;

const RUN: &str = r#"{"schema":"run-report/2",
 "engine":{"name":"mzLab","version":"9.9.9","commit":"abcdef1","platform":"native","modules":{"mzlab-cli":"aa"}},
 "plan_sha256":"ff","total_ms":1500,
 "inputs":[{"name":"t0.mzML","bytes":120,"sha256":"11","type":"mzml"},
           {"name":"t30.mzML","bytes":130,"sha256":"22","type":"mzml"}],
 "lists":[{"name":"massbank.mzlib","bytes":900,"sha256":"33","type":"library"}],
 "steps":[{"instance":"det","step":"features.detect@2","algorithm":"centwave@1","status":"ok","ms":900,
           "params":[{"name":"min_height","value":1000,"state":"fixed","origin":"user"},
                     {"name":"mz_tol","value":7.5,"state":"estimated","proof":"sigma 1.9 ppm on 4120 centroids"},
                     {"name":"snr","value":3,"state":"fixed","origin":"default"}],
           "warnings":["warn.features.levelsHigh"],"params_sha256":"cc"}],
 "levels":{"files":2,"rows":40,"auto":{"4":30,"5":10},"other":{}}}"#;

const SAMPLES: &str = r#"{"schema":"samples/1","columns":[],
 "samples":[{"file":"t0.mzML","sha256":"11","kind":"t0","time":0,"time_unit":"min","time_min":0,"series":"TiO2","polarity":"+"},
            {"file":"t30.mzML","sha256":"22","kind":"sample","time":30,"time_unit":"min","time_min":30,"series":"TiO2","polarity":"+"}]}"#;

const REGISTRY: &str = r#"[{"schema":"step/1","id":"features.detect","version":2,"title":"Find signals",
  "params":{"type":"object","properties":{"snr":{"title":"S/N","type":"number","default":3},
     "mz_tol":{"title":"m/z tolerance","type":"number","default":null,"x-unit":"ppm","x-estimate":true}}},
  "references":[{"doi":"10.1186/1471-2105-9-504","citation_key":"tautenhahn2008highly","note":"centWave"}],
  "algorithms":[{"id":"centwave","version":1,"title":"centWave",
     "params":{"type":"object","properties":{"min_height":{"title":"Lowest height","type":"number","default":500,"x-unit":"counts"}}}}]}]"#;

fn sheets() -> Vec<Sheet> {
    methods_sheets(
        RUN.as_bytes(),
        Some(SAMPLES.as_bytes()),
        Some(REGISTRY.as_bytes()),
        None,
    )
    .unwrap()
}

/// The cell `column` of the first row whose first cell is `key`.
fn find(s: &Sheet, key: &str, column: usize) -> String {
    let header: Vec<String> = s.rows[0].iter().map(as_text).collect();
    let row = s
        .rows
        .iter()
        .find(|r| as_text(&r[0]) == key)
        .unwrap_or_else(|| panic!("no row {key} in {:?}", header));
    as_text(&row[column])
}

fn as_text(c: &Cell) -> String {
    match c {
        Cell::Empty => String::new(),
        Cell::Num(x) => format!("{x}"),
        Cell::Word(s) | Cell::Text(s) => s.clone(),
    }
}

#[test]
fn the_seven_sheets_come_in_one_order() {
    let names: Vec<String> = sheets().iter().map(|s| s.name.clone()).collect();
    assert_eq!(
        names,
        [
            "Parameters",
            "Files",
            "Libraries",
            "Versions",
            "Steps",
            "Levels",
            "References"
        ]
    );
}

#[test]
fn every_parameter_says_where_its_value_comes_from() {
    let all = sheets();
    let p = &all[0];
    let (name, value, unit, default, source, evidence) = (5, 7, 8, 9, 10, 11);
    let row = |key: &str, col: usize| {
        let r = p
            .rows
            .iter()
            .find(|r| as_text(&r[name]) == key)
            .expect("parameter");
        as_text(&r[col])
    };
    // the user raised the lowest height of the algorithm above its default
    assert_eq!(row("min_height", value), "1000");
    assert_eq!(row("min_height", default), "500");
    assert_eq!(row("min_height", unit), "counts");
    assert_eq!(row("min_height", source), USER);
    // the same value as the default
    assert_eq!(row("snr", source), DEFAULT);
    // measured by the step, with its proof
    assert_eq!(row("mz_tol", source), ESTIMATED);
    assert_eq!(row("mz_tol", unit), "ppm");
    assert_eq!(row("mz_tol", evidence), "sigma 1.9 ppm on 4120 centroids");
    assert_eq!(find(p, "features.detect", 2), "det");
}

#[test]
fn only_a_value_a_person_gave_is_changed_by_you() {
    let source = |origin: &str| {
        let run = RUN.replace(",\"origin\":\"user\"", origin);
        let all = methods_sheets(run.as_bytes(), None, Some(REGISTRY.as_bytes()), None).unwrap();
        let of = |r: &&Vec<Cell>| as_text(&r[5]) == "min_height";
        as_text(&all[0].rows.iter().find(of).unwrap()[10])
    };
    assert_eq!(source(",\"origin\":\"user\""), USER);
    assert_eq!(source(",\"origin\":\"plan\""), PLAN);
    // a record of a version that did not keep it accuses nobody
    assert_eq!(source(""), UNKNOWN);
}

#[test]
fn a_file_takes_the_role_and_the_time_of_the_sample_list() {
    let all = sheets();
    let f = &all[1];
    assert_eq!(f.rows.len(), 3);
    assert_eq!(find(f, "t30.mzML", 4), "sample");
    assert_eq!(find(f, "t30.mzML", 8), "30");
    assert_eq!(find(f, "t30.mzML", 9), "TiO2");
    assert_eq!(find(f, "t0.mzML", 4), "t0");
}

#[test]
fn without_a_sample_list_the_role_columns_stay_empty() {
    let all = methods_sheets(RUN.as_bytes(), None, Some(REGISTRY.as_bytes()), None).unwrap();
    let f = &all[1];
    assert_eq!(find(f, "t30.mzML", 2), "130");
    assert_eq!(find(f, "t30.mzML", 4), "");
}

#[test]
fn an_injection_order_of_zero_is_not_known_and_stays_empty() {
    let samples = SAMPLES
        .replacen("\"series\"", "\"injection_order\":0,\"series\"", 1)
        .replace("\"time\":30,", "\"time\":30,\"injection_order\":2,");
    let all = methods_sheets(
        RUN.as_bytes(),
        Some(samples.as_bytes()),
        Some(REGISTRY.as_bytes()),
        None,
    )
    .unwrap();
    assert_eq!(find(&all[1], "t0.mzML", 17), "");
    assert_eq!(find(&all[1], "t30.mzML", 17), "2");
}

#[test]
fn the_versions_steps_levels_and_references_hold_the_run() {
    let all = sheets();
    assert_eq!(find(&all[2], "massbank.mzlib", 1), "library");
    assert_eq!(find(&all[3], "version", 1), "9.9.9");
    assert_eq!(find(&all[3], "commit", 1), "abcdef1");
    assert_eq!(find(&all[3], "module mzlab-cli", 1), "aa");
    // the time of a step is in seconds, the warnings are on its row
    assert_eq!(find(&all[4], "det", 6), "0.9");
    assert_eq!(find(&all[4], "det", 9), "warn.features.levelsHigh");
    assert_eq!(find(&all[5], "4", 1), "30");
    assert_eq!(find(&all[5], "rows with a level", 1), "40");
    assert_eq!(
        find(&all[6], "features.detect", 2),
        "10.1186/1471-2105-9-504"
    );
    assert!(all[6].rows.iter().any(|r| as_text(&r[0]) == "mzLab"));
}

#[test]
fn the_workbook_is_a_zip_with_one_part_per_sheet() {
    let book = methods_workbook(RUN.as_bytes(), None, Some(REGISTRY.as_bytes()), None).unwrap();
    let parts = mzlab_core::zip::unzip_stored(&book).unwrap();
    let names: Vec<&str> = parts.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names.len(), 12);
    assert!(names.contains(&"xl/worksheets/sheet7.xml"));
    assert!(!names.contains(&"xl/worksheets/sheet8.xml"));
    let book = String::from_utf8(
        parts
            .iter()
            .find(|(n, _)| n == "xl/workbook.xml")
            .unwrap()
            .1
            .clone(),
    )
    .unwrap();
    assert!(book.contains("name=\"References\""));
}

#[test]
fn a_record_of_another_kind_is_refused() {
    let err = methods_sheets(b"{\"schema\":\"prov/1\"}", None, None, None).unwrap_err();
    assert_eq!(err.key, "err.run_report.prov");
}

#[test]
fn the_json_has_the_cells_of_the_workbook() {
    let text = methods_tables(
        RUN.as_bytes(),
        Some(SAMPLES.as_bytes()),
        Some(REGISTRY.as_bytes()),
        None,
    )
    .unwrap();
    let doc = parse(text.as_bytes()).unwrap();
    assert_eq!(field(&doc, "schema"), "methods-sheets/1");
    let got = doc.get("sheets").unwrap().arr();
    let want = sheets();
    assert_eq!(got.len(), want.len());
    for (g, w) in got.iter().zip(&want) {
        assert_eq!(field(g, "name"), w.name);
        let rows = g.get("rows").unwrap().arr();
        assert_eq!(rows.len(), w.rows.len());
        for (a, b) in rows.iter().zip(&w.rows) {
            let cells: Vec<String> = a.arr().iter().map(|v| as_text(&cell(Some(v)))).collect();
            assert_eq!(cells, b.iter().map(as_text).collect::<Vec<_>>());
        }
    }
    assert!(
        text.contains(r#""min_height","",1000,"counts",500,"changed by you",null"#),
        "{text}"
    );
    assert!(methods_tables(b"{}", None, None, None).is_err());
}
