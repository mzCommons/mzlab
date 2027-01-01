//! The metadata table as spreadsheets and older versions write it, read by `import`, and the columns `export` writes. Invented values only.

use super::{route_all, table_from_value, table_to_json, Cell, Column, ColumnType, Sample, Table};
use crate::error::Error;
use crate::json::{parse, Out, Value};

fn files(names: &[&str]) -> String {
    table_to_json(&Table {
        samples: (names.iter().zip(1..))
            .map(|(n, i)| Sample::new(n, "", i))
            .collect(),
        columns: Vec::new(),
    })
}

fn import(samples: &str, text: &str) -> Result<Value, Error> {
    let mut input = Out::default();
    input.raw(r#"{"add_columns":true,"samples":"#).raw(samples);
    input.raw(r#","text":"#).str(text).raw("}");
    parse(route_all("import", &input.0)?.as_bytes())
}

fn table(doc: &Value) -> Table {
    table_from_value(doc.get("samples").unwrap()).unwrap()
}

fn list<'a>(doc: &'a Value, key: &str) -> &'a [Value] {
    doc.get("report").unwrap().get(key).unwrap().arr()
}

#[test]
fn the_export_starts_with_the_mzmine_columns_and_reads_back() {
    let start = files(&["a.mzML", "blank.mzML"]);
    let filled = import(
        &start,
        "filename\tsample_type\ttime\ttime_unit\tconcentration\tconcentration_unit\na.mzML\tsample\t0\th\t\t\nblank.mzML\tblank\t\t\t2.5\tµg/L\n",
    )
    .unwrap();
    let mut input = Out::default();
    input
        .raw(r#"{"samples":"#)
        .raw(&table_to_json(&table(&filled)))
        .raw("}");
    let out = parse(route_all("export", &input.0).unwrap().as_bytes()).unwrap();
    let text = out.get("text").and_then(Value::str).unwrap();
    assert!(
        text.starts_with("filename\tsample_type\ttime\ttime_unit\tconcentration\tconcentration_unit\treplicate\ttime_confirmed"),
        "{text}"
    );
    let again = import(&table_to_json(&table(&filled)), text).unwrap();
    assert_eq!(
        table_to_json(&table(&again)),
        table_to_json(&table(&filled))
    );
    assert!(list(&again, "choices").is_empty());
}

#[test]
fn a_spreadsheet_file_with_a_sep_line_commas_and_guarded_names_matches_the_files() {
    let start = files(&["a, \"b\" 1.mzML", "-20C.mzML", "'plain'.mzML"]);
    let text = "sep=;\r\nFilename;Sample-Type;Time;Time Unit\r\n\"a, \"\"b\"\" 1.mzML\";QC;1,5;h\r\n'-20C.mzML;sample;1;\r\n'plain'.mzML;sample;2;\r\n";
    let doc = import(&start, text).unwrap();
    assert!(list(&doc, "unmatched_rows").is_empty());
    let t = table(&doc);
    assert_eq!(
        (t.samples[0].kind.as_str(), t.samples[0].time_min),
        ("qc", Some(90.0))
    );
    assert_eq!(t.samples[1].time, Some(1.0));
    assert_eq!(t.samples[2].time, Some(2.0));
}

#[test]
fn an_old_export_with_t0_a_dark_and_a_dropped_column_still_reads() {
    let start = files(&["x_t0.mzML", "b.mzML", "d.mzML"]);
    let text = "filename\tsample_type\ttime\ttime_unit\tblank_type\nx_t0.mzML\tt0\t\tmin\t\nb.mzML\tblank\t\t\tsolvent\nd.mzML\tdark\t-30\tmin\t\n";
    let doc = import(&start, text).unwrap();
    assert!(list(&doc, "unknown_roles").is_empty());
    let t = table(&doc);
    assert_eq!(t.samples[1].kind, "blank");
    assert_eq!(
        (t.samples[2].kind.as_str(), t.samples[2].time),
        ("dark", Some(-30.0))
    );
}

#[test]
fn an_unknown_role_is_named_with_its_row_and_left_alone() {
    let doc = import(
        &files(&["y.mzML"]),
        "filename\tsample_type\ny.mzML\tweird\n",
    )
    .unwrap();
    let unknown = &list(&doc, "unknown_roles")[0];
    assert_eq!(unknown.get("row").and_then(Value::f64), Some(2.0));
    assert_eq!(unknown.get("value").and_then(Value::str), Some("weird"));
    assert_eq!(table(&doc).samples[0].kind, "sample");
}

#[test]
fn a_table_that_cannot_be_read_whole_is_refused_with_its_row() {
    let start = files(&["a.mzML", "b.mzML"]);
    for (text, row) in [
        ("filename,time,time_unit\na.mzML,1,\nb.mzML,1,weeks\n", "3"),
        ("filename,time,Time\na.mzML,0,1\n", "1"),
        ("filename,,time\na.mzML,0,1\n", "1"),
        ("filename,time\na.mzML,0\nb.mzML,1,5\n", "3"),
        ("filename,note\na.mzML,x\nb.mzML,\"unclosed\n", ""),
    ] {
        let e = import(&start, text).unwrap_err();
        assert_eq!(e.key, "error.badCsv", "{text}");
        let at = e.params.iter().find(|p| p.0 == "row").map(|p| p.1.as_str());
        assert!(row.is_empty() || at == Some(row), "{text}: {at:?}");
    }
    assert!(import(&start, "a,b\n1,2\n").is_err(), "no file column");
}

#[test]
fn quoted_multiline_values_empty_cells_and_zero_survive_every_separator() {
    let start = files(&["α, \"one\".mzML", "b.mzML"]);
    for sep in [",", ";", "\t"] {
        for file in ["file", "file_name"] {
            let text = format!("{file}{sep}note{sep}time\n\"α, \"\"one\"\".mzML\"{sep}\"two\n# still data\n\nlines\"{sep}0\nb.mzML{sep}{sep}\n");
            let doc = import(&start, &text).unwrap();
            let t = table(&doc);
            assert_eq!(t.samples[0].note, "two\n# still data\n\nlines", "{sep:?}");
            assert_eq!(t.samples[0].time, Some(0.0));
            assert_eq!(t.samples[1].time, None);
        }
    }
}

#[test]
fn a_name_that_fits_two_files_changes_neither_and_an_unknown_hash_never_falls_back() {
    for pair in [["A.raw", "A.mzML"], ["A.raw#1", "A.raw#2"]] {
        let doc = import(
            &files(&[pair[0], pair[1]]),
            "filename\tsample_type\nA\tblank\n",
        )
        .unwrap();
        assert_eq!(
            list(&doc, "unmatched_rows")[0]
                .get("why")
                .and_then(Value::str),
            Some("ambiguous")
        );
        assert!(table(&doc).samples.iter().all(|s| s.kind == "sample"));
    }
    for key in ["sha256", "sub_sample"] {
        let text = format!("file,{key},time\na.mzML,unknown,1\n");
        let doc = import(&files(&["a.mzML"]), &text).unwrap();
        assert_eq!(list(&doc, "unmatched_rows").len(), 1, "{key}");
        assert_eq!(table(&doc).samples[0].time, None);
    }
}

#[test]
fn a_provenance_line_of_an_export_is_skipped() {
    let start = files(&["x.mzML"]);
    let doc = import(
        &start,
        "# mzLab 0.0.0 test line\nfilename\tsample_type\nx.mzML\tqc\n",
    )
    .unwrap();
    assert_eq!(table(&doc).samples[0].kind, "qc");
}

/// One file with a value of `temp` in K and the source of it.
fn heated(unit: &str, value: f64, source: &str) -> Table {
    let mut sample = Sample::new("a.mzML", "", 1);
    sample.set_extra("temp", Cell::Number(value));
    sample.provenance = vec![("temp".into(), source.into())];
    let mut column = Column::new("temp", ColumnType::Number);
    column.unit = Some(unit.into());
    Table {
        samples: vec![sample],
        columns: vec![column],
    }
}

fn exported(t: &Table) -> String {
    let mut input = Out::default();
    input.raw(r#"{"samples":"#).raw(&table_to_json(t)).raw("}");
    let out = parse(route_all("export", &input.0).unwrap().as_bytes()).unwrap();
    out.get("text").and_then(Value::str).unwrap().to_string()
}

#[test]
fn two_headers_of_one_field_are_refused() {
    let start = table_to_json(&heated("K", 1.0, "by hand"));
    for head in [
        "filename,temp,temp (K)",
        "filename,temp (K),temp",
        "filename,concentration,dose",
        "filename,replicate,replicate_group",
    ] {
        let row = match head.ends_with("group") {
            true => "a.mzML,A,B",
            false => "a.mzML,3,4",
        };
        let e = import(&start, &format!("{head}\n{row}\n")).unwrap_err();
        assert_eq!(e.key, "error.badCsv", "{head}");
    }
}

#[test]
fn a_column_that_is_not_used_keeps_the_source_of_the_value() {
    let table_in_k = exported(&heated("K", 3.0, "src.csv row 2"));
    let kept = heated("V", 99.0, "keep");
    let done = import(&table_to_json(&kept), &table_in_k).unwrap();
    let sample = &table(&done).samples[0];
    assert_eq!(sample.extra_of("temp"), Some(&Cell::Number(99.0)));
    assert!(sample.provenance.contains(&("temp".into(), "keep".into())));
    // a value typed by hand has no source, and an ignored column gives it none
    let mut bare = kept.clone();
    bare.samples[0].provenance.clear();
    let done = import(&table_to_json(&bare), &table_in_k).unwrap();
    assert!(table(&done).samples[0]
        .provenance
        .iter()
        .all(|(k, _)| k != "temp"));
    // an empty cell keeps the value and its source
    let emptied = table_in_k.replace(",3,", ",,").replace("\t3\t", "\t\t");
    let done = import(&table_to_json(&heated("K", 99.0, "keep")), &emptied).unwrap();
    let sample = &table(&done).samples[0];
    assert!(sample.provenance.contains(&("temp".into(), "keep".into())));
}

#[test]
fn a_column_named_like_another_with_its_unit_still_reads_back() {
    let mut t = heated("K", 3.0, "by hand");
    t.columns.push(Column::new("temp (K)", ColumnType::Number));
    t.samples[0].set_extra("temp (K)", Cell::Number(4.0));
    let text = exported(&t);
    let done = import(&table_to_json(&t), &text).unwrap();
    assert_eq!(table(&done), t, "{text}");
}
