use crate::json::{parse, Value};
use crate::samples::import::import;

fn run(csv: &str) -> crate::error::Result<Value> {
    let csv = csv.replace('\n', "\\n").replace('\t', "\\t");
    let files = r#"[{"name":"a.mzML"},{"name":"b.mzML"},{"name":"c.mzML"}]"#;
    let out = import(&format!(r#"{{"text":"{csv}","files":{files}}}"#))?;
    Ok(parse(out.as_bytes()).unwrap())
}

fn sample(doc: &Value, i: usize) -> &Value {
    &doc.get("samples").unwrap().get("samples").unwrap().arr()[i]
}

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::str).unwrap_or("")
}

fn num(v: &Value, k: &str) -> Option<f64> {
    v.get(k).and_then(Value::f64)
}

/// The columns the web export of the sample table writes.
const WEB: &str = "filename\tsample_type\ttime\ttime_unit\tconcentration\tconcentration_unit\treplicate\ttime_confirmed\n";

#[test]
fn the_web_export_of_the_table_is_read_back_whole() {
    let doc = run(&format!(
        "{WEB}a.mzML\tblank\t\t\t\t\t\t\nb.mzML\tsample\t2\th\t5\tmg/L\t3\tno\nc.mzML\tdark\t-30\tmin\t\t\t\t\n"
    ))
    .unwrap();
    assert_eq!(text(sample(&doc, 0), "kind"), "blank");
    assert_eq!(num(sample(&doc, 0), "time"), None);
    let b = sample(&doc, 1);
    assert_eq!(num(b, "time"), Some(2.0));
    assert_eq!(text(b, "time_unit"), "h");
    assert_eq!(num(b, "time_min"), Some(120.0));
    assert_eq!(num(b, "concentration"), Some(5.0));
    assert_eq!(text(b, "concentration_unit"), "mg/L");
    assert_eq!(num(b, "replicate"), Some(3.0));
    assert_eq!(b.get("time_confirmed"), Some(&Value::Bool(false)));
    let c = sample(&doc, 2);
    assert_eq!(num(c, "time_min"), Some(-30.0));
    assert_eq!(c.get("time_confirmed"), Some(&Value::Bool(true)));
    let columns = doc.get("report").unwrap().get("columns").unwrap().arr();
    assert!(columns.iter().all(|m| text(m, "usage") != "ignored"));
}

#[test]
fn replicates_follow_the_times_of_the_table_and_time_min_is_in_minutes() {
    let doc = run("file,time_min\na.mzML,10\nb.mzML,10\nc.mzML,20").unwrap();
    for (i, want) in [(0, 1.0), (1, 2.0), (2, 1.0)] {
        assert_eq!(num(sample(&doc, i), "replicate"), Some(want), "{i}");
    }
    assert_eq!(text(sample(&doc, 0), "time_unit"), "min");
}

#[test]
fn bad_values_and_two_columns_for_one_field_name_row_and_column() {
    for (csv, row, column) in [
        ("file,time\na.mzML,soon", 2.0, "time"),
        ("file,time,time_unit\na.mzML,1,weeks", 2.0, "time_unit"),
        ("file,time_min,time_unit\na.mzML,1,h", 2.0, "time_unit"),
        ("file,concentration\na.mzML,high", 2.0, "concentration"),
        ("file,replicate\na.mzML,0", 2.0, "replicate"),
        ("file,time_confirmed\na.mzML,maybe", 2.0, "time_confirmed"),
        ("file,time,time_min\na.mzML,1,1", 1.0, "time_min"),
    ] {
        let e = run(csv).unwrap_err();
        let text = format!("{e:?}");
        assert!(
            text.contains(column) && text.contains(&format!("{}", row as u32)),
            "{csv}: {text}"
        );
    }
}

#[test]
fn two_role_columns_that_disagree_refuse_the_table() {
    assert!(run("file,role,sample_type\na.mzML,blank,blank\n").is_ok());
    assert!(run("file,role,sample_type\na.mzML,blank,\n").is_ok());
    let err = run("file,role,sample_type\na.mzML,blank,qc\n").unwrap_err();
    assert_eq!(err.key, "error.badCsv", "{err:?}");
}

#[test]
fn a_date_column_keeps_its_unit_and_refuses_what_is_not_an_iso_date() {
    use crate::samples::{table_from_json, table_to_json, Cell, Column, ColumnType};
    let date = Column::new("started", ColumnType::Date);
    for ok in [
        "2024-02-29",
        "2026-03-01T09:30",
        "2026-03-01T09:30:05Z",
        "2026-03-01T09:30+01:00",
    ] {
        assert!(date.accepts(&Cell::Text(ok.into())), "{ok}");
    }
    for no in [
        "2026-02-29",
        "01/03/2026",
        "2026-13-01",
        "2026-03-01 09:30",
        "2026-03-01T24:00",
        "2026-03-01T09:30+0100",
        "",
    ] {
        assert!(!date.accepts(&Cell::Text(no.into())), "{no}");
    }
    let doc = br#"{"schema":"samples/1","columns":[{"kind":"date","name":"started"},{"kind":"number","name":"temperature","unit":"degC"}],"samples":[]}"#;
    let table = table_from_json(doc).unwrap();
    assert_eq!(table.columns[1].unit.as_deref(), Some("degC"));
    assert_eq!(
        table_from_json(table_to_json(&table).as_bytes()).unwrap(),
        table
    );
}
