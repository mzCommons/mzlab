//! `samples::import` on the CSV files that real exports produce: a BOM, CRLF line ends, quoted fields with commas and line breaks, repeated headers,
//! blank lines and Windows paths as keys. Each case must give the same table as its plain form; a row is a record of the CSV (the header is row 1).

use super::import::{run, sample, what};

const FILES: [&str; 2] = ["run_a.mzML", "run_b.mzML"];

/// The sample names and roles of the two files after the import.
fn names(text: &str) -> [(String, String); 2] {
    let d = run(&FILES, text);
    FILES.map(|f| {
        let s = sample(&d, f);
        (
            s["sample_id"].as_str().unwrap().to_string(),
            s["kind"].as_str().unwrap().to_string(),
        )
    })
}

fn plain() -> [(String, String); 2] {
    names("file,sample,role\nrun_a.mzML,S-1,dark\nrun_b.mzML,S-2,std\n")
}

#[test]
fn a_utf8_bom_does_not_spoil_the_first_header() {
    let d = run(
        &FILES,
        "\u{feff}file,sample,role\nrun_a.mzML,S-1,dark\nrun_b.mzML,S-2,std\n",
    );
    assert_eq!(d["report"]["status"], "complete");
    assert!(what(&d, "ignored_column").is_empty());
    assert_eq!(
        names("\u{feff}file,sample,role\nrun_a.mzML,S-1,dark\nrun_b.mzML,S-2,std\n"),
        plain()
    );
}

#[test]
fn a_sep_line_of_a_spreadsheet_is_not_the_header() {
    let d = run(
        &FILES,
        "sep=;\r\nfile;sample;role\r\nrun_a.mzML;S-1;dark\r\nrun_b.mzML;S-2;std\r\n;;\r\n",
    );
    assert_eq!(d["report"]["status"], "complete");
    assert_eq!(
        names("sep=,\nfile,sample,role\nrun_a.mzML,S-1,dark\nrun_b.mzML,S-2,std\n"),
        plain()
    );
}

#[test]
fn crlf_and_a_missing_final_newline_read_like_lf() {
    let crlf = "file,sample,role\r\nrun_a.mzML,S-1,dark\r\nrun_b.mzML,S-2,std";
    assert_eq!(names(crlf), plain());
    assert_eq!(run(&FILES, crlf)["report"]["status"], "complete");
}

#[test]
fn a_quoted_field_keeps_its_comma_and_its_line_break() {
    let text =
        "file,sample,role\nrun_a.mzML,\"S-1, rep 1\nsecond line\",dark\nrun_b.mzML,S-2,std\n";
    let d = run(&FILES, text);
    assert_eq!(
        sample(&d, "run_a.mzML")["sample_id"],
        "S-1, rep 1\nsecond line"
    );
    assert_eq!(d["report"]["rows"], 2);
    assert_eq!(d["report"]["status"], "complete");
    // a row is a record, not a line: the line break inside the quotes does not add one (the header is row 1)
    let dup = run(&FILES, &format!("{text}run_b.mzML,S-9,std\n"));
    assert_eq!(
        dup["report"]["duplicates"][0]["rows"],
        serde_json::json!([3, 4])
    );
}

#[test]
fn a_repeated_header_uses_the_first_column_and_logs_the_other() {
    let d = run(
        &FILES,
        "file,sample,sample,role\nrun_a.mzML,S-1,OTHER,dark\nrun_b.mzML,S-2,OTHER,std\n",
    );
    assert_eq!(sample(&d, "run_a.mzML")["sample_id"], "S-1");
    let ignored = what(&d, "ignored_column");
    assert_eq!(ignored.len(), 1);
    assert_eq!(ignored[0]["from"], "sample");
}

#[test]
fn empty_lines_are_skipped_and_do_not_count_as_rows() {
    let text =
        "file,sample,role\n\nrun_a.mzML,S-1,dark\n,,\n\nrun_b.mzML,S-2,std\nrun_x.mzML,S-3,std\n";
    let d = run(&FILES, text);
    assert_eq!(d["report"]["rows"], 3);
    // `,,` has no value: it is skipped too, but it is a record, so it counts (header 1, run_a 2, `,,` 3, run_b 4, run_x 5)
    assert_eq!(d["report"]["unmatched_rows"][0]["row"], 5);
    assert_eq!(d["report"]["unmatched_rows"][0]["file"], "run_x.mzML");
    assert_eq!(sample(&d, "run_b.mzML")["sample_id"], "S-2");
}

#[test]
fn a_windows_or_posix_path_as_key_names_the_file_by_its_last_part() {
    let text =
        "file,sample,role\nC:\\data\\batch 1\\run_a.mzML,S-1,dark\n/mnt/data/run_b,S-2,std\n";
    let d = run(&FILES, text);
    assert_eq!(d["report"]["status"], "complete");
    assert_eq!(names(text), plain());
    // the second key has no extension: the match is by stem and is logged as such
    assert_eq!(what(&d, "match:stem").len(), 1);
}

#[test]
fn a_name_guarded_against_formulas_is_the_name_of_the_file() {
    let d = run(&["-20C.mzML"], "file,sample,role\n'-20C.mzML,'+S,dark\n");
    assert_eq!(d["report"]["status"], "complete", "{d}");
    assert_eq!(sample(&d, "-20C.mzML")["sample_id"], "+S");
}

fn keyed(text: &str, table: &super::Table) -> super::Value {
    let doc: super::Value = serde_json::from_str(&super::table_to_json(table)).unwrap();
    let input = serde_json::json!({"samples": doc, "text": text});
    let out = super::samples::route_all("import", &input.to_string()).unwrap();
    serde_json::from_str(&out).unwrap()
}

#[test]
fn a_hash_survives_a_rename_but_never_falls_back_to_another_file() {
    let mut t = super::table(&FILES);
    t.samples[0].sha256 = "aa".into();
    t.samples[1].sha256 = "bb".into();
    let d = keyed("sha256,sample\nbb,B\naa,A\n", &t);
    assert_eq!(d["report"]["status"], "complete");
    assert_eq!(sample(&d, FILES[0])["sample_id"], "A");
    assert_eq!(sample(&d, FILES[1])["sample_id"], "B");

    let d = keyed(
        "file,sha256,sample\nold.mzML,aa,A\nrun_b.mzML,cc,X\nrun_b.mzML,aa,Y\n",
        &t,
    );
    assert_eq!(d["report"]["matched"], 1);
    assert_eq!(d["report"]["unmatched_rows"][0]["row"], 3);
    assert_eq!(d["report"]["unmatched_rows"][1]["row"], 4);
    assert_eq!(sample(&d, FILES[0])["sample_id"], "A");
    assert_eq!(sample(&d, FILES[1])["sample_id"], t.samples[1].sample_id);
}

#[test]
fn a_shared_hash_needs_the_sub_sample_to_identify_the_injection() {
    let mut t = super::table(&["pair.wiff", "pair.wiff"]);
    for (s, sub) in t.samples.iter_mut().zip(["left", "right"]) {
        s.sha256 = "aa".into();
        s.sub = sub.into();
    }
    let d = keyed("sha256,sample\naa,X\n", &t);
    assert_eq!(d["report"]["matched"], 0);
    let d = keyed("sha256,sub_sample,sample\naa,right,B\naa,left,A\n", &t);
    assert_eq!(d["report"]["status"], "complete");
    for s in d["samples"]["samples"].as_array().unwrap() {
        let expected = if s["sub_sample"] == "left" { "A" } else { "B" };
        assert_eq!(s["sample_id"], expected);
    }
}

#[test]
fn preview_tracks_identity_aliases_typed_and_ignored_columns_in_header_order() {
    use super::samples::{Column, ColumnType};
    let mut t = super::table(&FILES);
    t.samples[0].sha256 = "aa".into();
    t.samples[1].sha256 = "bb".into();
    t.columns.push(Column::new("Dose α", ColumnType::Number));
    for sep in [",", ";", "\t"] {
        let text = "sha256,file,sample,role,Dose α,sample,vial\nbb,old.raw,B,std,0,X,1\naa,older.raw,A,dark,,Y,2\n".replace(',', sep);
        let d = keyed(&text, &t);
        assert_eq!(
            d["report"]["columns"],
            serde_json::json!([
                {"header":"sha256","target":"sha256","usage":"identity"},
                {"header":"file","target":"file","usage":"identity"},
                {"header":"sample","target":"sample_id","usage":"field"},
                {"header":"role","target":"kind","usage":"field"},
                {"header":"Dose α","target":"Dose α","usage":"number"},
                {"header":"sample","target":"","usage":"ignored"},
                {"header":"vial","target":"","usage":"ignored"}
            ])
        );
        assert_eq!(sample(&d, FILES[1])["sample_id"], "B");
        assert_eq!(sample(&d, FILES[1])["extra"]["Dose α"], 0);
        assert!(sample(&d, FILES[0])["extra"]["Dose α"].is_null());
    }
}

#[test]
fn keyed_export_preserves_quoted_text_and_blank_subtypes() {
    let mut t = super::table(&FILES);
    for (s, subtype) in t.samples.iter_mut().zip(["wash", "procedure"]) {
        s.kind = "blank".into();
        s.blank_kind = Some(subtype.into());
        s.sha256 = subtype.into();
        s.sub = format!(" {subtype} ");
        s.sample_id = format!("+{subtype} α ");
        s.group = " β,γ ".into();
    }
    let doc: super::Value = serde_json::from_str(&super::table_to_json(&t)).unwrap();
    let mut reversed = doc.clone();
    reversed["samples"].as_array_mut().unwrap().reverse();
    for sep in [",", ";", "\t"] {
        let input = serde_json::json!({"samples": reversed, "separator": sep});
        let out = super::samples::csv_write(&input.to_string()).unwrap();
        let csv: super::Value = serde_json::from_str(&out).unwrap();
        let d = keyed(csv["text"].as_str().unwrap(), &t);
        assert_eq!(d["report"]["status"], "complete");
        assert_eq!(d["samples"], doc);
    }
}

#[test]
fn blank_subtypes_are_checked_and_unspecified_values_survive() {
    let mut t = super::table(&["run.raw"]);
    let s = &mut t.samples[0];
    s.kind = "blank".into();
    s.blank_kind = Some("wash".into());
    let d = keyed("file,kind,blank_kind\nrun.raw,blank,\n", &t);
    assert_eq!(sample(&d, "run.raw")["blank_kind"], "wash");
    let d = keyed("file,role,blank_kind\nrun.raw,blank,solvent\n", &t);
    assert_eq!(sample(&d, "run.raw")["blank_kind"], "solvent");
    assert_eq!(d["report"]["columns"][2]["usage"], "field");
    let d = keyed("file,role\nrun.raw,sample\n", &t);
    assert!(sample(&d, "run.raw")["blank_kind"].is_null());
    for row in ["sample,wash", "wash,procedure", "blank,unknown"] {
        let input = serde_json::json!({
            "files": [{"name": "run.raw"}],
            "text": format!("file,kind,blank_kind\nrun.raw,{row}\n")
        });
        let err = super::samples::route_all("import", &input.to_string()).unwrap_err();
        assert_eq!(err.key, "error.badCsv");
    }
}
