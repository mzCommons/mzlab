//! `sample table --json` and `--out`: the JSON answer is accepted as `--json`, written to a file with `--out`, and `--text` with `--json` is a usage error.

use crate::execute;

fn run(args: &[&str]) -> (u8, Vec<u8>, String) {
    let o = execute(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    (o.code, o.stdout, o.stderr)
}

fn names(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("mzlab_table_out_{tag}_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let p = d.join("names.txt");
    std::fs::write(&p, "A_T00\nA_T05\nBLK\n").unwrap();
    p
}

#[test]
fn json_is_accepted_and_out_writes_the_same_bytes() {
    let n = names("json");
    let n = n.to_str().unwrap();
    let (code, plain, _) = run(&["sample", "table", "--names", n]);
    assert_eq!(code, 0);
    let (code, json, err) = run(&["sample", "table", "--names", n, "--json"]);
    assert_eq!((code, &json), (0, &plain), "{err}");
    let out = std::path::Path::new(n).with_file_name("samples.json");
    let (code, stdout, err) = run(&[
        "sample",
        "table",
        "--names",
        n,
        "--out",
        out.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{err}");
    assert!(stdout.is_empty());
    assert!(err.contains("auto:"), "the decisions stay on stderr: {err}");
    assert_eq!(std::fs::read(&out).unwrap(), plain);
}

#[test]
fn bad_out_and_text_with_json_have_their_exit_codes() {
    let n = names("bad");
    let n = n.to_str().unwrap();
    let (code, _, _) = run(&["sample", "table", "--names", n, "--text", "--json"]);
    assert_eq!(code, 2);
    let (code, _, _) = run(&["sample", "table", "--names", n, "--out"]);
    assert_eq!(code, 2);
    let (code, _, _) = run(&[
        "sample",
        "table",
        "--names",
        n,
        "--out",
        "/nonexistent/dir/s.json",
    ]);
    assert_eq!(code, 6);
}

#[test]
fn the_help_of_sample_table_is_its_own() {
    let (code, out, _) = run(&["sample", "table", "--help"]);
    let t = String::from_utf8(out).unwrap();
    assert_eq!(code, 0);
    assert!(
        t.contains("usage: mzlab-cli sample table ")
            && t.contains("--out PATH")
            && t.contains("tp.dig_lr"),
        "{t}"
    );
    assert!(
        !t.contains("sample vars") && !t.contains("--has a,b"),
        "{t}"
    );
}

#[test]
fn roles_gives_the_bytes_of_the_engine_route_and_candidates_are_opt_in() {
    let (code, out, _) = run(&["sample", "roles", "Bianco solvente_1.mzML", "pooled QC 2"]);
    let body = r#"{"names":["Bianco solvente_1.mzML","pooled QC 2"],"candidates":false}"#;
    let core = mzlab_core::samples::route_app("role_suggest", body).unwrap();
    assert_eq!((code, String::from_utf8(out).unwrap()), (0, core + "\n"));
    // NAME words and `--names` (even `-`) are alternatives, never mixed
    let (code, _, _) = run(&["sample", "roles", "--names", "-", "blank_1"]);
    assert_eq!(code, 2);
    // no source at all is an error, never a read of the standard input
    let (code, _, _) = run(&["sample", "roles"]);
    assert_eq!(code, 2);
    let (_, off, _) = run(&["sample", "roles", "空白样_01"]);
    let (_, on, _) = run(&["sample", "roles", "空白样_01", "--candidates"]);
    assert!(String::from_utf8(off)
        .unwrap()
        .contains("\"decision\":\"none\""));
    assert!(String::from_utf8(on)
        .unwrap()
        .contains("\"decision\":\"suggest\""));
}

#[test]
fn preview_gives_the_bytes_of_the_engine_route_and_needs_a_source() {
    let (code, out, _) = run(&["sample", "preview", "BT02_S07_t0_rep2", "S_30min_gradient"]);
    let core = mzlab_core::samples::route_app(
        "name_preview",
        r#"{"names":["BT02_S07_t0_rep2","S_30min_gradient"],"candidates":false}"#,
    )
    .unwrap();
    assert_eq!((code, String::from_utf8(out).unwrap()), (0, core + "\n"));
    assert_eq!(run(&["sample", "preview"]).0, 2);
    assert_eq!(run(&["sample", "preview", "a", "--candidates"]).0, 2);
}

/// A batch in one container, its blank injected twice: one row per sample, under the names `peak table` gives them, and both blanks are blanks.
#[test]
fn a_wiff_with_several_samples_gives_a_row_for_each() {
    let dir = std::env::temp_dir().join(format!("mzlab_table_wiff_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let tools = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools");
    let made = std::process::Command::new("python3")
        .arg(tools.join("wiff_grande.py"))
        .arg(&dir)
        .args(["--name", "Batch5", "--names", "MQ,Std_A,MQ"])
        .args(["--samples", "3", "--scans", "4", "--points", "20"])
        .output()
        .expect("python3 is needed by this test");
    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
    let wiff = dir.join("Batch5.wiff");
    let (code, out, err) = run(&["sample", "table", wiff.to_str().unwrap()]);
    assert_eq!(code, 0, "{err}");
    let doc: serde_json::Value = serde_json::from_slice(&out).unwrap();
    let rows: Vec<(&str, &str)> = doc["samples"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| (s["file"].as_str().unwrap(), s["kind"].as_str().unwrap()))
        .collect();
    assert_eq!(
        rows,
        [
            ("MQ (Batch5 _1).mzML", "blank"),
            ("Std_A.mzML", "std"),
            ("MQ (Batch5 _3).mzML", "blank")
        ]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Exporting the table and importing it unchanged changes no sample: no time gets confirmed, no role, series or replicate moves.
#[test]
fn the_text_table_imports_back_with_no_change() {
    let dir = std::env::temp_dir().join(format!("mzlab-table-back-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let names = dir.join("names.txt");
    std::fs::write(
        &names,
        "Run_T00\nRun_T30\nRun_dark_T30\nQC_1\nStd_1ppm\nWash_1\n",
    )
    .unwrap();
    let n = names.to_str().unwrap();
    let (samples, table, back) = (dir.join("s.json"), dir.join("t.tsv"), dir.join("back.json"));
    let (s, t, b) = (
        samples.to_str().unwrap(),
        table.to_str().unwrap(),
        back.to_str().unwrap(),
    );
    assert_eq!(run(&["sample", "table", "--names", n, "--out", s]).0, 0);
    assert_eq!(
        run(&["sample", "table", "--names", n, "--text", "--out", t]).0,
        0
    );
    let (code, _, err) = run(&["sample", "import", t, "--samples", s, "--out", b]);
    assert_eq!(code, 0, "{err}");
    let read = |p: &std::path::Path| mzlab_core::json::parse(&std::fs::read(p).unwrap()).unwrap();
    assert_eq!(
        read(&samples).get("samples"),
        read(&back).get("samples"),
        "{err}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
