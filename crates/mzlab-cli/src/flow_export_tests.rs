//! `export.table_csv` and `export.mztab` in a plan: a `.mzfeat` written by the real store on invented rows gives the same bytes as the page asks of
//! the table `.wasm` (`table_file`), for each kind of file, and a second run writes them again.

use std::path::Path;

use mzlab_core::budget::sha256_hex;
use mzlab_feat::recipe::Recipe;
use mzlab_feat::samples::{self, propose};
use mzlab_feat::store::{write_table, Origin, Slice};
use mzlab_feat::table::{Aligned, CELL_ABSENT, CELL_DETECTED, CELL_NA};
use mzlab_ops::run::table::core::table_file;

const NAMES: [&str; 3] = ["blank.mzML", "s_t0.mzML", "s_t10.mzML"];

fn table() -> Vec<u8> {
    table_in(Recipe::default())
}

fn table_in(recipe: Recipe) -> Vec<u8> {
    write_table(&aligned(false), &recipe, &Origin::default())
}

/// The three invented rows; `na` makes the last file of row 1 a cell it did not measure (`CELL_NA`, NaN area).
fn aligned(na: bool) -> Aligned {
    let rows: [(f64, f64, [f64; 3]); 3] = [
        (200.0, 5.0, [1e6, 1e6, 2e6]),
        (250.1, 6.0, [0.0, 5e5, 9e5]),
        (300.2, 7.0, [8e5, 9e5, 8e5]),
    ];
    let mut t = Aligned::with_capacity(3, rows.len());
    for (mz, rt, areas) in rows {
        t.mz.push(mz);
        t.rt.push(rt);
        for a in areas {
            t.area.push(a);
            t.height.push((a / 10.0) as f32);
            t.apex_rt.push(rt as f32);
            t.width.push(0.1);
            t.state
                .push(if a > 0.0 { CELL_DETECTED } else { CELL_ABSENT });
        }
    }
    if na {
        t.state[5] = CELL_NA;
        t.area[5] = f64::NAN;
    }
    t
}

fn samples_text() -> String {
    let files: Vec<(String, String)> = NAMES
        .iter()
        .map(|n| (n.to_string(), "00".repeat(32)))
        .collect();
    samples::to_json(&propose(&files))
}

fn dir(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("mzlab_cli_export_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("work")).unwrap();
    std::fs::write(d.join("table.mzfeat"), table()).unwrap();
    std::fs::write(d.join("samples.json"), samples_text()).unwrap();
    d
}

/// Runs one export step of the plan and gives the text of the file it wrote.
fn run(d: &Path, step: &str, params: &str, file: &str) -> Result<String, String> {
    let plan = format!(
        r#"{{"format":"mzflow/2","inputs":[{{"name":"table.mzfeat","type":"table"}},{{"name":"samples.json","type":"samples"}}],"steps":[
        {{"id":"e","step":"{step}","in":{{"table":"file:table.mzfeat","samples":"file:samples.json"}},"params":{params}}}]}}"#
    );
    let (run, prov) = crate::flow::run_plan(plan.as_bytes(), d, &d.join("work"), 1, None)
        .map_err(|e| e.key.to_string())?;
    if !run.skipped.is_empty() || prov.contains("\"error\"") {
        return Err(prov);
    }
    Ok(std::fs::read_to_string(d.join("work").join(file)).unwrap())
}

fn page_of(t: &[u8], pol: i32, kind: &str) -> String {
    table_file(
        &mut Slice(t),
        t.len() as u64,
        &samples_text(),
        "",
        &sha256_hex(t),
        pol,
        kind,
    )
    .unwrap()
}

fn page(kind: &str) -> String {
    page_of(&table(), 1, kind)
}

#[test]
fn every_kind_of_csv_is_the_file_of_the_page() {
    let d = dir("csv");
    for kind in ["full", "full_mzmine", "quant", "csv_semicolon"] {
        let got = run(
            &d,
            "export.table_csv@1",
            &format!(r#"{{"kind":"{kind}"}}"#),
            "e.csv",
        )
        .unwrap();
        assert_eq!(got, page(kind), "{kind}");
        assert_eq!(
            got,
            run(
                &d,
                "export.table_csv@1",
                &format!(r#"{{"kind":"{kind}"}}"#),
                "e.csv"
            )
            .unwrap()
        );
    }
    // no parameter writes the "full" file
    assert_eq!(
        run(&d, "export.table_csv@1", "{}", "e.csv").unwrap(),
        page("full")
    );
    assert!(page("full").contains("datafile:s_t0:area"));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn mztab_is_the_file_of_the_page() {
    let d = dir("mztab");
    let got = run(&d, "export.mztab@1", "{}", "e.mzTab").unwrap();
    assert_eq!(got, page("mztab"));
    assert!(got.contains("MTD\tmzTab-version\t2.0.0-M"), "{got}");
    assert_eq!(got, run(&d, "export.mztab@1", "{}", "e.mzTab").unwrap());
    let _ = std::fs::remove_dir_all(&d);
}

/// `cell_state` on: the plan writes the bytes of the page kind `mztab_state`; off (or false) it writes the default file.
#[test]
fn mztab_cell_state_is_the_file_of_the_page() {
    let d = dir("mztab_state");
    let on = run(&d, "export.mztab@1", r#"{"cell_state":true}"#, "e.mzTab").unwrap();
    assert_eq!(on, page("mztab_state"));
    assert!(on.contains("opt_assay[1]_cell_state"), "{on}");
    let off = run(&d, "export.mztab@1", r#"{"cell_state":false}"#, "e.mzTab").unwrap();
    assert_eq!(off, page("mztab"));
    assert_eq!(off, run(&d, "export.mztab@1", "{}", "e.mzTab").unwrap());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_view_without_its_origin_is_refused_with_its_key() {
    let d = dir("view");
    std::fs::write(
        d.join("table.mzfeat"),
        r#"{"digest":"x","rows":[],"factors":[],"counts":{}}"#,
    )
    .unwrap();
    let err = run(&d, "export.mztab@1", "{}", "e.mzTab").unwrap_err();
    assert!(err.contains("err.flow.export.view"), "{err}");
    let _ = std::fs::remove_dir_all(&d);
}

/// filter -> export: the plan exits cleanly and writes the rows the filter keeps, the bytes of the page for the same rules.
#[test]
fn a_filter_then_an_export_writes_the_rows_of_the_view() {
    let d = dir("filter");
    for (kind, ext, step) in [
        ("full", "csv", "export.table_csv@1"),
        ("mztab", "mzTab", "export.mztab@1"),
    ] {
        let params = if kind == "mztab" {
            "{}".to_string()
        } else {
            format!(r#"{{"kind":"{kind}"}}"#)
        };
        let plan = format!(
            r#"{{"format":"mzflow/2","inputs":[{{"name":"table.mzfeat","type":"table"}},{{"name":"samples.json","type":"samples"}}],"steps":[
            {{"id":"f","step":"table.filter@2","in":{{"table":"file:table.mzfeat","samples":"file:samples.json"}},"params":{{"blank_ratio":3}}}},
            {{"id":"e","step":"{step}","in":{{"table":"f.table","samples":"file:samples.json"}},"params":{params}}}]}}"#
        );
        let (run, prov) =
            crate::flow::run_plan(plan.as_bytes(), &d, &d.join("work"), 1, None).unwrap();
        assert!(
            run.skipped.is_empty() && !prov.contains("\"error\""),
            "{prov}"
        );
        let got = std::fs::read_to_string(d.join("work").join(format!("e.{ext}"))).unwrap();
        let view = std::fs::read_to_string(d.join("work/f.json")).unwrap();
        let (_, spec) = mzlab_ops::run::table::core::view_origin(&view).unwrap();
        let t = table();
        let want = table_file(
            &mut Slice(&t),
            t.len() as u64,
            &samples_text(),
            &spec,
            &sha256_hex(&t),
            1,
            kind,
        )
        .unwrap();
        assert_eq!(got, want, "{kind}");
        // only the row with no blank peak (m/z 250.1) is left; the whole table has all three
        let whole = page_of(&t, 1, kind);
        assert!(
            got.contains("250.1") && !got.contains("300.2") && whole.contains("300.2"),
            "{got}"
        );
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_polarity_of_the_recipe_reaches_the_file() {
    let d = dir("neg");
    let mut recipe = Recipe::default();
    recipe.detect.polarity = Some(-1);
    let t = table_in(recipe);
    std::fs::write(d.join("table.mzfeat"), &t).unwrap();
    let got = run(&d, "export.mztab@1", "{}", "e.mzTab").unwrap();
    assert_eq!(got, page_of(&t, -1, "mztab"));
    assert_ne!(got, page_of(&t, 1, "mztab"));
    let _ = std::fs::remove_dir_all(&d);
}

/// `na_state` on: the aligned CSV writes `NA` for a cell the file did not measure, in the bytes of the page kinds `full_na` and `full_mzmine_na`; off (or left
/// out) the cell stays `UNKNOWN` and the file is the one before the parameter.
#[test]
fn na_state_writes_na_apart_from_absent_and_off_keeps_the_bytes() {
    let d = dir("na_state");
    let t = write_table(&aligned(true), &Recipe::default(), &Origin::default());
    std::fs::write(d.join("table.mzfeat"), &t).unwrap();
    for (kind, page_kind) in [("full", "full_na"), ("full_mzmine", "full_mzmine_na")] {
        let on = run(
            &d,
            "export.table_csv@1",
            &format!(r#"{{"kind":"{kind}","na_state":true}}"#),
            "e.csv",
        )
        .unwrap();
        assert_eq!(on, page_of(&t, 1, page_kind), "{kind}");
        assert!(on.lines().nth(2).unwrap().ends_with(",NA"), "{on}");
        assert_eq!(
            on.matches(",NA").count(),
            1,
            "the absent cell stays UNKNOWN: {on}"
        );
        let off = run(
            &d,
            "export.table_csv@1",
            &format!(r#"{{"kind":"{kind}","na_state":false}}"#),
            "e.csv",
        )
        .unwrap();
        assert_eq!(off, page_of(&t, 1, kind), "{kind}");
        assert!(!off.contains(",NA"), "{off}");
    }
    let left_out = run(&d, "export.table_csv@1", "{}", "e.csv").unwrap();
    assert_eq!(left_out, page_of(&t, 1, "full"));
    // a table with no `CELL_NA` cell gives the same bytes with the parameter on
    let plain = table();
    assert_eq!(page_of(&plain, 1, "full_na"), page_of(&plain, 1, "full"));
    let _ = std::fs::remove_dir_all(&d);
}

/// `blank_fold` on: the plan writes the bytes of the page kind with the `_fold` suffix (the extra last column); off (or left out) it writes the default file.
#[test]
fn blank_fold_is_the_file_of_the_page_and_off_keeps_the_bytes() {
    let d = dir("blank_fold");
    for (kind, page_kind) in [("full", "full_fold"), ("full_mzmine", "full_mzmine_fold")] {
        let on = run(
            &d,
            "export.table_csv@1",
            &format!(r#"{{"kind":"{kind}","blank_fold":true}}"#),
            "e.csv",
        )
        .unwrap();
        assert_eq!(on, page(page_kind), "{kind}");
        assert!(on.lines().next().unwrap().ends_with(",blank_fold"), "{on}");
        let off = run(
            &d,
            "export.table_csv@1",
            &format!(r#"{{"kind":"{kind}","blank_fold":false}}"#),
            "e.csv",
        )
        .unwrap();
        assert_eq!(off, page(kind), "{kind}");
        assert!(!off.contains("blank_fold"), "{off}");
    }
    let _ = std::fs::remove_dir_all(&d);
}

/// `qc_rsd` on: the plan writes the bytes of the page kind with the `_qc` suffix (the QC columns at the end); off (or left out) it writes the default file.
#[test]
fn qc_rsd_is_the_file_of_the_page_and_off_keeps_the_bytes() {
    let d = dir("qc_rsd");
    for (kind, page_kind) in [("full", "full_qc"), ("full_mzmine", "full_mzmine_qc")] {
        let on = run(
            &d,
            "export.table_csv@1",
            &format!(r#"{{"kind":"{kind}","qc_rsd":true}}"#),
            "e.csv",
        )
        .unwrap();
        assert_eq!(on, page(page_kind), "{kind}");
        assert!(
            on.lines()
                .next()
                .unwrap()
                .ends_with(",qc_rsd_area,qc_rsd_height,qc_n"),
            "{on}"
        );
        let off = run(
            &d,
            "export.table_csv@1",
            &format!(r#"{{"kind":"{kind}","qc_rsd":false}}"#),
            "e.csv",
        )
        .unwrap();
        assert_eq!(off, page(kind), "{kind}");
        assert!(!off.contains("qc_rsd"), "{off}");
    }
    let both = run(
        &d,
        "export.table_csv@1",
        r#"{"blank_fold":true,"qc_rsd":true}"#,
        "e.csv",
    )
    .unwrap();
    assert_eq!(both, page("full_fold_qc"));
    let _ = std::fs::remove_dir_all(&d);
}

/// A table whose files pass many 64 KiB pieces: what `export_file` streams to disk is the text of the page, with its size and SHA-256.
#[test]
fn a_streamed_file_is_the_text_of_the_page_with_its_hash() {
    let mut t = Aligned::with_capacity(3, 4000);
    for r in 0..4000 {
        t.mz.push(100.0 + r as f64 * 0.0123);
        t.rt.push(1.0 + (r % 900) as f64 * 0.011);
        for k in 0..3 {
            let a = if (r + k) % 5 == 0 {
                0.0
            } else {
                1e5 + (r * 7 + k) as f64 * 13.7
            };
            t.area.push(a);
            t.height.push((a / 10.0) as f32);
            t.apex_rt.push(1.0);
            t.width.push(0.1);
            t.state
                .push(if a > 0.0 { CELL_DETECTED } else { CELL_ABSENT });
        }
    }
    let table = write_table(&t, &Recipe::default(), &Origin::default());
    let d = dir("stream");
    for kind in ["full", "quant", "csv_semicolon", "xlsx_rows", "mztab"] {
        let out = d.join(format!("big.{kind}"));
        let (bytes, sha) =
            crate::flow_export::export_file(&table, samples_text().as_bytes(), kind, &[], "", &out)
                .unwrap();
        let got = std::fs::read(&out).unwrap();
        let want = page_of(&table, 1, kind);
        assert!(want.len() > 3 * 64 * 1024, "{kind}: {}", want.len());
        assert_eq!(got, want.as_bytes(), "{kind}");
        assert_eq!((bytes, sha), (got.len() as u64, sha256_hex(&got)), "{kind}");
    }
    // A failed destination must not be classified as an unreadable input.
    let missing = d.join("no/such/dir/x.csv");
    let e = crate::flow_export::export_file(
        &table,
        samples_text().as_bytes(),
        "full",
        &[],
        "",
        &missing,
    )
    .unwrap_err();
    assert_eq!(e.key, "err.cli.out");
    assert_eq!(crate::exit::code_of_key(e.key), crate::exit::OUTPUT);
    assert!(e.params.contains(&("path", missing.display().to_string())));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn failed_export_file_preserves_existing_file_and_removes_part() {
    let d = dir("atomic-fail");
    let out = d.join("keep.csv");
    std::fs::write(&out, b"previous").unwrap();
    let e = crate::flow_export::export_file(
        b"not-a-valid-table",
        samples_text().as_bytes(),
        "full",
        &[],
        "",
        &out,
    )
    .unwrap_err();
    assert_ne!(e.key, "");
    assert_eq!(std::fs::read(&out).unwrap(), b"previous");
    assert!(!crate::flow_out::lock::part_of(&out).exists());
    let _ = std::fs::remove_dir_all(&d);
}
