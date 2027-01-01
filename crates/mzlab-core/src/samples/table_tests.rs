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

/// The file of the target: the fields a free column must never be taken for all hold something.
fn filled() -> Sample {
    let mut sample = Sample::new("a.mzML", "", 1);
    (sample.group, sample.note) = ("g1".into(), "n1".into());
    (sample.reactor_id, sample.channel_id) = ("R1".into(), "c1".into());
    (sample.adsorption_time, sample.adsorption_time_unit) = (Some(5.0), "min".into());
    sample.set_time(Some(3.0), "min");
    (sample.conc, sample.unit) = (Some(2.0), Some("mg/L".into()));
    sample
}

/// Exports `filled()` with the free columns `columns` and imports the table back into `filled()`: every value lands where it was.
fn reads_back(columns: &[(String, Option<&str>)]) {
    let mut sample = filled();
    let mut declared = Vec::new();
    for (n, (name, unit)) in columns.iter().enumerate() {
        let mut column = Column::new(name, ColumnType::Number);
        column.unit = unit.map(String::from);
        declared.push(column);
        sample.set_extra(name, Cell::Number(10.0 + n as f64));
    }
    let t = Table {
        samples: vec![sample],
        columns: declared,
    };
    let target = Table {
        samples: vec![filled()],
        columns: Vec::new(),
    };
    // comma and tab, as JSON writes them
    for sep in [",", "\\t"] {
        let mut input = Out::default();
        input.raw(r#"{"samples":"#).raw(&table_to_json(&t));
        input.raw(r#","separator":""#).raw(sep).raw(r#""}"#);
        let out = parse(route_all("export", &input.0).unwrap().as_bytes()).unwrap();
        let text = out.get("text").and_then(Value::str).unwrap().to_string();
        let mut done = table(&import(&table_to_json(&target), &text).unwrap());
        done.samples[0].provenance.clear();
        let mut want = t.clone();
        for table in [&mut done, &mut want] {
            table.samples[0].extra.sort_by(|a, b| a.0.cmp(&b.0));
            table.columns.sort_by(|a, b| a.name.cmp(&b.name));
        }
        assert_eq!(done, want, "{columns:?}\n{text}");
    }
}

#[test]
fn a_free_column_is_never_read_as_a_field_or_as_another_column() {
    let one = |n: &str, u: Option<&'static str>| (n.to_string(), u);
    reads_back(&[one("temp", Some("K")), one("temp (K)", Some("x"))]);
    reads_back(&[one("group", Some("s")), one("group (s)", None)]);
    reads_back(&[
        one("group", None),
        one("extra:group", Some("m")),
        one("group (m)", None),
    ]);
    reads_back(&[one("dose", None), one("concentration", None)]);
    reads_back(&[one("irradiation_time", Some("s")), one("Time Min", None)]);
    // names made of the words the readers look for, at random (xorshift, so a failure repeats)
    const WORDS: [&str; 20] = [
        "group",
        "time",
        "time_min",
        "dose",
        "Concentration",
        "reactor",
        "adsorption_min",
        "phase",
        "note",
        "sample",
        "temp",
        "extra:",
        " ",
        " (s)",
        "(m)",
        "_",
        "unit",
        "\"",
        ",",
        "=",
    ];
    const UNITS: [Option<&str>; 6] = [
        None,
        Some("s"),
        Some("m"),
        Some("K"),
        Some("min"),
        Some("s) (m"),
    ];
    let mut state = 0x2545_f491_4f6c_dd1d_u64;
    let mut pick = |n: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state % n as u64) as usize
    };
    for _ in 0..1500 {
        let mut columns: Vec<(String, Option<&str>)> = Vec::new();
        while columns.len() < 2 + pick(3) {
            let name: String = (0..=pick(3)).map(|_| WORDS[pick(WORDS.len())]).collect();
            let name = name.trim().to_string();
            if !name.is_empty() && columns.iter().all(|(n, _)| *n != name) {
                columns.push((name, UNITS[pick(UNITS.len())]));
            }
        }
        reads_back(&columns);
    }
}

#[test]
fn an_emptied_or_dropped_column_gives_no_source_to_the_value_kept() {
    let told = [("channel_id", "c1"), ("reactor_id", "R1")];
    let mut written = Sample::new("a.mzML", "", 1);
    (written.channel_id, written.reactor_id) = ("c1".into(), "R1".into());
    (written.adsorption_time, written.adsorption_time_unit) = (Some(5.0), "min".into());
    written.provenance = (told.iter().map(|(k, _)| (*k, "old.csv row 2")))
        .chain([("adsorption_time", "old.csv row 2")])
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    written.provenance.sort();
    let mut typed = Sample::new("a.mzML", "", 1);
    (typed.channel_id, typed.reactor_id) = ("c2".into(), "R2".into());
    (typed.adsorption_time, typed.adsorption_time_unit) = (Some(9.0), "min".into());
    let (written, typed) = (
        Table {
            samples: vec![written],
            columns: Vec::new(),
        },
        Table {
            samples: vec![typed],
            columns: Vec::new(),
        },
    );
    let text = exported(&written);
    // the same table with the three columns emptied, then without them
    let head: Vec<&str> = text.lines().next().unwrap().split('\t').collect();
    let cleared = |h: &str| {
        h.starts_with("channel") || h.starts_with("reactor") || h.starts_with("adsorption")
    };
    let rewrite = |drop: bool| {
        let lines = text.lines().enumerate().map(|(n, line)| {
            let cells = line.split('\t').zip(&head);
            let cells = cells.filter(|(_, h)| !(drop && cleared(h)));
            let cells: Vec<&str> = cells
                .map(|(c, h)| if n > 0 && cleared(h) { "" } else { c })
                .collect();
            cells.join("\t") + "\n"
        });
        lines.collect::<String>()
    };
    for drop in [false, true] {
        let table_text = rewrite(drop);
        let done = import(&table_to_json(&typed), &table_text).unwrap();
        let sample = &table(&done).samples[0];
        assert_eq!(sample.channel_id, "c2", "{table_text}");
        for key in ["channel_id", "reactor_id", "adsorption_time"] {
            assert!(
                sample.provenance.iter().all(|(k, _)| k != key),
                "{key}: {table_text}"
            );
        }
    }
}
