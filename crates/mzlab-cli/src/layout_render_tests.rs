//! `layout render`: the CSV of each panel is the one of the route it calls, skipped panels are listed, `--dry-run` writes nothing, and the exit codes are pinned.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]
use crate::execute;

fn run(a: &[&str]) -> crate::Outcome {
    execute(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>())
}

fn scratch(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("mzlab_cli_render_{}_{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn layout(d: &std::path::Path, text: &str) -> String {
    let p = d.join("l.json");
    std::fs::write(&p, text).unwrap();
    p.to_str().unwrap().to_string()
}

const ALL: &str = r#"{"schema":"layout/1","name":"all","panels":[{"type":"chrom","trace":"tic"},{"type":"mrm"},{"type":"xic","mz":"364.1","tol":"0.5"},{"type":"spec","rt_range":["1","2"]},{"type":"map"}]}"#;

#[test]
fn each_panel_is_the_csv_of_its_route_and_the_rest_is_listed() {
    let Some(data) = crate::extract::tests::synthetic() else {
        return;
    };
    let (d, mrm) = (scratch("all"), data.join("B_MRM.mzML"));
    let (l, f, out) = (layout(&d, ALL), mrm.to_str().unwrap(), d.join("out"));
    let o = run(&["layout", "render", &l, f, "--out", out.to_str().unwrap()]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(
        std::fs::read(out.join("render.json")).unwrap(),
        o.stdout,
        "stdout and render.json are the same bytes"
    );
    let why: Vec<&str> = v["panels"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["reason"].as_str().unwrap())
        .collect();
    assert_eq!(why, ["", "", "no_spectra", "no_spectra", "no_full_scan"]);
    let tic = run(&[
        "trace", "chrom", f, "--id", "tic", "--whole", "--format", "csv",
    ]);
    assert_eq!(
        std::fs::read(out.join("B_MRM/01-chrom.csv")).unwrap(),
        tic.stdout
    );
    let srm = run(&[
        "trace",
        "chrom",
        f,
        "--id",
        "srm:364.1>194.1@20",
        "--whole",
        "--format",
        "csv",
    ]);
    assert_eq!(
        std::fs::read(out.join("B_MRM/02-mrm.csv")).unwrap(),
        srm.stdout,
        "an MRM panel with no trace takes the first transition"
    );
    assert!(!out.join("B_MRM/03-xic.csv").exists());
}

#[test]
fn a_panel_with_no_range_no_mz_or_no_csv_route_is_skipped() {
    let Some(data) = crate::extract::tests::synthetic() else {
        return;
    };
    let d = scratch("skip");
    let l = layout(
        &d,
        r#"{"schema":"layout/1","panels":[{"type":"xic","mz":"abc","tol":"0.5"},{"type":"xic","mz":"364.1","tol":"x"},{"type":"spec"},{"type":"map"}]}"#,
    );
    let ms2 = data.join("C_IDA.mzML");
    let o = run(&["layout", "render", &l, ms2.to_str().unwrap(), "--dry-run"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    let why: Vec<&str> = v["panels"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["reason"].as_str().unwrap())
        .collect();
    assert_eq!(why, ["no_mz", "bad_tol", "no_range", "no_csv_route"]);
}

#[test]
fn dry_run_writes_nothing_and_names_the_files() {
    let Some(data) = crate::extract::tests::synthetic() else {
        return;
    };
    let d = scratch("dry");
    let l = layout(&d, ALL);
    let out = d.join("out");
    let mrm = data.join("B_MRM.mzML");
    let o = run(&[
        "layout",
        "render",
        &l,
        mrm.to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
        "--dry-run",
    ]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(!out.exists());
    assert!(String::from_utf8(o.stdout)
        .unwrap()
        .contains("B_MRM/01-chrom.csv"));
}

#[test]
fn exit_codes() {
    let d = scratch("codes");
    let good = layout(&d, ALL);
    let bad = d.join("bad.json");
    std::fs::write(&bad, r#"{"schema":"layout/1","panels":[{"type":"pie"}]}"#).unwrap();
    let other = d.join("o.json");
    std::fs::write(&other, "{}").unwrap();
    let f = "/nonexistent/x.mzML";
    assert_eq!(
        run(&["layout", "render", &good]).code,
        2,
        "needs a data file"
    );
    assert_eq!(run(&["layout", "render", &good, f]).code, 2, "needs --out");
    assert_eq!(
        run(&[
            "layout",
            "render",
            &good,
            f,
            "--out",
            d.join("o").to_str().unwrap()
        ])
        .code,
        4
    );
    assert_eq!(
        run(&["layout", "render", other.to_str().unwrap(), f, "--dry-run"]).code,
        3
    );
    assert_eq!(
        run(&["layout", "render", "/nonexistent/l.json", f, "--dry-run"]).code,
        4
    );
    assert_eq!(run(&["layout", "render", &good, f, "--bogus"]).code, 2);
    assert_eq!(run(&["layout", "render", "--help"]).code, 0);
}

#[test]
fn dry_run_json_keeps_the_report_and_distinguishes_input_errors() {
    let (dir, data) = crate::extract::tests::mzml_file("layout_dry_json");
    let out = dir.join("out");
    let valid = layout(&dir, r#"{"schema":"layout/1","panels":[{"type":"chrom"}]}"#);
    let invalid = dir.join("invalid.json");
    std::fs::write(
        &invalid,
        r#"{"schema":"layout/1","panels":[{"type":"pie"}]}"#,
    )
    .unwrap();
    let other = dir.join("other.json");
    std::fs::write(&other, "{}").unwrap();
    let missing = dir.join("missing.json");
    for (input, code, error) in [
        (valid.as_str(), 0, None),
        (invalid.to_str().unwrap(), 1, None),
        (other.to_str().unwrap(), 3, Some("err.layout.notLayout")),
        (missing.to_str().unwrap(), 4, Some("err.cli.file")),
    ] {
        let mut args = vec![
            "layout",
            "render",
            input,
            &data,
            "--dry-run",
            "--out",
            out.to_str().unwrap(),
        ];
        let plain = run(&args);
        assert_eq!(plain.code, code, "{input}: {}", plain.stderr);
        assert!(!out.exists());
        args.push("--json");
        let json = run(&args);
        assert_eq!(json.code, code, "{input}: {}", json.stderr);
        assert!(!out.exists());
        let doc: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
        if let Some(key) = error {
            assert_eq!(doc["schema"], "error/1");
            assert_eq!(doc["code"], code);
            assert_eq!(doc["error_key"], key);
        } else {
            assert_eq!(json.stdout, plain.stdout);
            assert_eq!(doc["schema"], "layout_render/1");
            assert_eq!(doc["dry_run"], true);
            assert_eq!(doc["ok"], code == 0);
        }
    }
}

#[test]
fn layout_render_catalog_describes_the_json_report_and_exit_codes() {
    let o = run(&["commands", "--json", "layout", "render"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let catalog: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    let render = &catalog["commands"][0];
    assert_eq!(render["stdout"]["format"], "json");
    assert_eq!(render["stdout"]["schema"], "layout_render/1");
    assert_eq!(render["exit_codes"], serde_json::json!([0, 1, 2, 3, 4, 6]));
}
