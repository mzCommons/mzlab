//! `csv_over`: a table laid over the files that are open. Only the filled cells change a file, the row finds its file by hash or by name, nothing is guessed.

use super::rich;
use mzlab_core::samples::{csv_over, csv_write, table_from_json, table_to_json, Cell, Table};
use serde_json::{json, Value};

fn lay(text: &str, over: &Table) -> (Vec<String>, Table) {
    let doc: Value = serde_json::from_str(&table_to_json(over)).unwrap();
    let r = csv_over(&json!({"text": text, "samples": doc}).to_string()).unwrap();
    let v: Value = serde_json::from_str(&r).unwrap();
    let files = v["files"].as_array().unwrap();
    (
        files
            .iter()
            .map(|f| f.as_str().unwrap().to_string())
            .collect(),
        table_from_json(v["samples"].to_string().as_bytes()).unwrap(),
    )
}

/// Four open files with a hash, a time, a role and a group.
fn open() -> Table {
    let mut t = rich();
    for (i, s) in t.samples.iter_mut().enumerate() {
        s.file = format!("S{}.mzML", i + 1);
        s.sha256 = format!("{:064x}", i + 1);
        s.set_time(Some(30.0), "min");
        s.time_confirmed = true;
        s.kind = "std".into();
        s.conc = Some(2.0);
        s.unit = Some("mg/L".into());
    }
    t
}

#[test]
fn a_partial_table_changes_only_its_filled_cells() {
    let t = open();
    let (files, got) = lay(
        "File,Series,Group,Note\nS1.mzML,A,,\nS2.mzML,,G2,kept\n",
        &t,
    );
    assert_eq!(files, ["S1.mzML", "S2.mzML"]);
    let mut want = t.clone();
    want.samples[0].series = "A".into();
    want.samples[1].group = "G2".into();
    want.samples[1].note = "kept".into();
    assert_eq!(table_to_json(&got), table_to_json(&want));
}

#[test]
fn the_unit_of_the_time_is_kept() {
    for head in ["Time,Time_unit", "time,time_unit"] {
        let (_, got) = lay(
            &format!("File,{head}\nS1.mzML,1.5,h\nS2.mzML,,h\n"),
            &open(),
        );
        let s = &got.samples[0];
        assert_eq!(
            (s.time, s.time_unit.as_str(), s.time_min),
            (Some(1.5), "h", Some(90.0))
        );
        assert_eq!(got.samples[1].time_min, Some(30.0));
    }
    let (_, got) = lay("Sample name;Time (min);Rep\nS1.mzML;7,5;3\n", &open());
    let s = &got.samples[0];
    assert_eq!((s.time_min, s.replicate), (Some(7.5), 3));
    assert!(s.time_confirmed);
}

#[test]
fn what_is_written_is_laid_back_unchanged() {
    let t = open();
    let doc: Value = serde_json::from_str(&table_to_json(&t)).unwrap();
    for sep in [",", ";", "\t"] {
        let w = csv_write(&json!({"samples": doc, "separator": sep}).to_string()).unwrap();
        let w: Value = serde_json::from_str(&w).unwrap();
        let (files, got) = lay(w["text"].as_str().unwrap(), &t);
        assert_eq!(files.len(), 4);
        assert_eq!(table_to_json(&got), table_to_json(&t), "sep {sep:?}");
    }
}

#[test]
fn a_row_finds_its_file_by_hash_then_by_name() {
    let mut t = open();
    t.samples[3].file = "deep/er/S4.mzML".into();
    let hash = format!("{:064X}", 3);
    let text = format!(
        "file,sha256,note\nother.mzML,{hash},a\nC:\\run\\S1.raw,,b\ns4,,x\nS4,,c\nS2.mzML,{:064x},d\n",
        99
    );
    let (files, got) = lay(&text, &t);
    // `s4` is not `S4`, and S2.mzML with another hash is another file: both are added
    assert_eq!(
        files,
        ["S3.mzML", "S1.mzML", "s4", "deep/er/S4.mzML", "S2.mzML"]
    );
    let note = |i: usize| got.samples[i].note.as_str();
    assert_eq!([note(0), note(1), note(2), note(3)], ["b", "", "a", "c"]);
    assert_eq!(got.samples.len(), 6);
    assert_eq!((got.samples[4].order, got.samples[5].order), (5, 6));
}

#[test]
fn a_name_that_fits_two_files_or_a_file_named_twice_is_added_not_guessed() {
    let mut t = open();
    t.samples[0].file = "a/S.mzML".into();
    t.samples[1].file = "b/S.mzML".into();
    let (_, got) = lay("file,note\nS.mzML,x\nS3.mzML,first\nS3.mzML,second\n", &t);
    assert_eq!(got.samples.len(), 6);
    assert_eq!(got.samples[0].note, "");
    assert_eq!(got.samples[2].note, "first");
    assert_eq!(got.samples[5].note, "second");
}

#[test]
fn a_file_of_several_samples_needs_the_sample() {
    let mut t = open();
    for i in 0..2 {
        t.samples[i].file = "run.wiff".into();
        t.samples[i].sha256 = format!("{:064x}", 7);
        t.samples[i].sub = (i + 1).to_string();
    }
    let (_, got) = lay("file,sub_sample,note\nrun.wiff,2,x\n", &t);
    assert_eq!((got.samples.len(), got.samples[1].note.as_str()), (4, "x"));
    let (_, got) = lay("file,note\nrun.wiff,x\n", &t);
    assert_eq!(got.samples.len(), 5);
}

#[test]
fn a_free_column_is_added_and_an_empty_quoted_cell_keeps_the_value() {
    let (_, got) = lay("file,alfa,pH\nS1.mzML,\"\",6.5\n", &open());
    let s = &got.samples[0];
    assert_eq!(s.extra_of("alfa"), Some(&Cell::Text("v0".into())));
    assert_eq!(s.extra_of("pH"), Some(&Cell::Number(6.5)));
    assert_eq!(got.columns.len(), 3);
}

#[test]
fn a_role_that_is_not_a_blank_drops_the_kind_of_blank() {
    let mut t = open();
    t.samples[0].kind = "blank".into();
    t.samples[0].blank_kind = Some("wash".into());
    let (_, got) = lay("file,role\nS1.mzML,sample\n", &t);
    assert_eq!(
        (got.samples[0].kind.as_str(), &got.samples[0].blank_kind),
        ("sample", &None)
    );
}

#[test]
fn a_table_with_no_file_column_is_refused() {
    let doc: Value = serde_json::from_str(&table_to_json(&open())).unwrap();
    let e = csv_over(&json!({"text": "a,b\n1,2\n", "samples": doc}).to_string()).unwrap_err();
    assert_eq!(e.key, "error.badCsv");
}

#[test]
fn a_file_of_that_name_with_another_content_gives_the_row_to_no_other_file() {
    let mut t = open();
    t.samples[0].file = "a.raw".into();
    t.samples[1].file = "a.mzML".into();
    t.samples[1].sha256 = String::new();
    let row = |name: &str| format!("file,sha256,note\n{name},{:064x},x\n", 9);
    for name in ["a.raw", "old/a.raw"] {
        let (_, got) = lay(&row(name), &t);
        assert_eq!(got.samples.len(), 5, "{name}");
        assert_eq!(got.samples[..4], t.samples[..], "{name}");
        assert_eq!(got.samples[4].note, "x");
    }
    // with no such file open, the name without extension still finds the file
    let (_, got) = lay(&row("a.wiff"), &t);
    assert_eq!((got.samples.len(), got.samples[1].note.as_str()), (4, "x"));
}
