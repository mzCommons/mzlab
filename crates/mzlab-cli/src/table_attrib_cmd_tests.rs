//! `mzlab-cli table attrib` on a synthetic table: a decision goes to the document beside the table (never the `.mzfeat`), the bytes are those of the engine
//! route the app and the site call, --dry-run, the exit codes (2, 3, 5) are pinned. Synthetic data only.

use std::path::PathBuf;

use mzlab_ops::run::table::core;

use crate::execute;
use crate::tests::{mzml, page_table};

fn run(args: &[&str]) -> (u8, String, String) {
    let all: Vec<String> = ["table", "attrib"]
        .iter()
        .chain(args)
        .map(|s| s.to_string())
        .collect();
    let o = execute(&all);
    (o.code, String::from_utf8(o.stdout).unwrap(), o.stderr)
}

struct Case {
    dir: PathBuf,
    table: Vec<u8>,
    samples: String,
}

fn case(tag: &str) -> Case {
    let dir = std::env::temp_dir().join(format!("mzlab_cli_attrib_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let files = vec![
        ("s_t0.mzML".to_string(), mzml(0.0)),
        ("s_t10.mzML".to_string(), mzml(10.0)),
    ];
    let (table, inputs) = page_table(&files, "");
    std::fs::write(dir.join("t.mzfeat"), &table).unwrap();
    let list = inputs
        .iter()
        .map(|(n, s)| format!("{{\"name\":\"{n}\",\"sha256\":\"{s}\"}}"))
        .collect::<Vec<_>>()
        .join(",");
    let samples = core::samples_json(&format!("{{\"files\":[{list}]}}")).unwrap();
    std::fs::write(dir.join("samples.json"), &samples).unwrap();
    Case {
        dir,
        table,
        samples,
    }
}

#[test]
fn the_cli_gives_the_bytes_of_the_engine_and_keeps_the_decision_in_the_run_file() {
    let c = case("bytes");
    let t = c.dir.join("t.mzfeat");
    let (code, out, err) = run(&[t.to_str().unwrap()]);
    assert_eq!(code, 0, "{err}");
    let want = core::attrib_json(
        &mut c.table.clone(),
        c.table.len() as u64,
        &c.samples,
        "{\"active\":0,\"actor\":\"user\",\"decisions\":\"\",\"op\":\"build\"}",
    )
    .unwrap();
    assert_eq!(out, want + "\n");
    assert!(
        !c.dir.join("t.attrib.json").exists(),
        "a build writes nothing"
    );
    let (code, out, err) = run(&[t.to_str().unwrap(), "--order", "evidence"]);
    assert_eq!(code, 0, "{err}");
    let want = core::attrib_json(
        &mut c.table.clone(),
        c.table.len() as u64,
        &c.samples,
        "{\"op\":\"build\",\"order\":\"evidence\"}",
    )
    .unwrap();
    assert_eq!(out, want + "\n");
    let (code, _, err) = run(&[
        t.to_str().unwrap(),
        "--decide",
        "1",
        "--level",
        "L2",
        "--reason",
        "RT",
        "--date",
        "2026-12-21",
    ]);
    assert_eq!(code, 0, "{err}");
    let saved = std::fs::read_to_string(c.dir.join("t.attrib.json")).unwrap();
    assert!(saved.contains("\"level\":\"L2\"") && saved.contains("attrib-decisions/1"));
    let (_, out, _) = run(&[t.to_str().unwrap()]);
    assert!(
        out.contains("\"decided\":\"L2\""),
        "the next run reads the file"
    );
    let (code, _, _) = run(&[t.to_str().unwrap(), "--clear", "1"]);
    assert_eq!(code, 0);
    assert!(!std::fs::read_to_string(c.dir.join("t.attrib.json"))
        .unwrap()
        .contains("L2"));
}

#[test]
fn a_dry_run_writes_nothing_and_errors_have_their_exit_codes() {
    let c = case("exits");
    let t = c.dir.join("t.mzfeat");
    let t = t.to_str().unwrap();
    let (code, _, _) = run(&[t, "--decide", "1", "--level", "L2", "--dry-run"]);
    assert_eq!(code, 0);
    assert!(!c.dir.join("t.attrib.json").exists());
    assert_eq!(run(&[t, "--decide", "1"]).0, 2, "--decide needs --level");
    assert_eq!(run(&[t, "--decide", "1", "--level", "L9"]).0, 3);
    assert_eq!(run(&[t, "--decide", "99999", "--level", "L2"]).0, 5);
    assert_eq!(run(&["--dry-run"]).0, 2);
    assert_eq!(run(&[t, "--order", "mz"]).0, 2);
}

#[test]
fn the_names_of_the_annotation_and_the_hits_reach_the_rows() {
    let c = case("annot");
    let t = c.dir.join("t.mzfeat");
    let annot = c.dir.join("annot.json");
    let hits = c.dir.join("hits.json");
    std::fs::write(
        &annot,
        r#"{"format":"annot/1","rows":[{"id":"1","level":"L2a","name":"Alpha"}]}"#,
    )
    .unwrap();
    std::fs::write(
        &hits,
        r#"{"hits":[{"query":"1","name":"Alpha"},{"query":"1","name":"Beta"}]}"#,
    )
    .unwrap();
    let (code, out, err) = run(&[
        t.to_str().unwrap(),
        "--annot",
        annot.to_str().unwrap(),
        "--hits",
        hits.to_str().unwrap(),
        "--dry-run",
    ]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("\"name\":\"Alpha\""), "{out}");
    assert!(out.contains("\"alternatives\":[\"Beta\"]"), "{out}");
    // a file that is not there is exit 4
    let (code, _, _) = run(&[t.to_str().unwrap(), "--annot", "/nonexistent/a.json"]);
    assert_eq!(code, 4);
}

#[test]
fn a_result_table_of_another_program_comes_back_as_candidates_and_the_bytes_are_the_engine_s() {
    let c = case("return");
    let t = c.dir.join("t.mzfeat");
    let f = c.dir.join("spectral_matches.tsv");
    let g = c.dir.join("gnps.tsv");
    let sirius = "mappingFeatureId\treferenceName\tsimilarity\tsharedPeaks\n1\tAlpha ref\t0.8\t5\n4000000\tNobody\t0.9\t3\n";
    let gnps = "#Scan#\tCompound_Name\tMQScore\tSharedPeaks\tMassDiff\tSpecMZ\n1\tMoNA:Alpha ref_CE10\t0.9\t6\t0.0001\t150.0\n";
    std::fs::write(&f, sirius).unwrap();
    std::fs::write(&g, gnps).unwrap();
    let (code, out, err) = run(&[
        t.to_str().unwrap(),
        "--return",
        f.to_str().unwrap(),
        "--return",
        g.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{err}");
    let req = {
        let q = |s: &str| format!("{:?}", s);
        format!(
            "{{\"op\":\"return\",\"files\":[{},{}]}}",
            q(sirius),
            q(gnps)
        )
    };
    let want =
        core::attrib_json(&mut c.table.clone(), c.table.len() as u64, &c.samples, &req).unwrap();
    assert_eq!(out.trim_end(), want);
    assert!(out.contains("\"format\":\"candidates/1\""), "{out}");
    // the row the table has not is counted, not dropped in silence
    assert!(out.contains("\"unknown\":1"), "{out}");
    // a file that is none of the tables is a read error (exit 3)
    let bad = c.dir.join("bad.csv");
    std::fs::write(&bad, "a,b\n1,2\n").unwrap();
    let (code, _, _) = run(&[t.to_str().unwrap(), "--return", bad.to_str().unwrap()]);
    assert_eq!(code, 3);
}

#[test]
fn a_decision_made_on_a_name_survives_a_later_decision_without_the_names() {
    let c = case("aside");
    let (t, who) = (c.dir.join("t.mzfeat"), c.dir.join("who.json"));
    let (t, w) = (t.to_str().unwrap(), who.to_str().unwrap());
    let ids = r#"[{"id":1,"level":"L3","name":"Alpha","alternatives":[],"polarity":"+"}]"#;
    std::fs::write(&who, ids).unwrap();
    let decide = |id: &str, level: &str, more: &[&str]| {
        run(&[&[t, "--decide", id, "--level", level], more].concat())
    };
    let saved = || std::fs::read_to_string(c.dir.join("t.attrib.json")).unwrap();
    assert_eq!(decide("1", "L2", &["--identities", w]).0, 0);
    // the names are forgotten: the first decision does not count, and is not erased
    let (code, out, err) = decide("2", "L4", &[]);
    assert_eq!(code, 0, "{err}");
    assert!(!out.contains("\"decided\":\"L2\"") && err.contains("1 decision(s) do not count now"));
    assert!(saved().contains("\"level\":\"L2\"") && saved().contains("\"level\":\"L4\""));
    let (_, out, err) = run(&[t, "--identities", w]);
    assert!(out.contains("\"decided\":\"L2\"") && out.contains("\"decided\":\"L4\""));
    assert!(err.is_empty(), "{err}");
    // the list beside the table, as `flow open` writes it, is read by itself
    std::fs::copy(&who, c.dir.join("t.identities.json")).unwrap();
    let (_, out, err) = decide("2", "L5", &[]);
    assert!(
        out.contains("\"decided\":\"L2\"") && err.is_empty(),
        "{err}"
    );
    std::fs::remove_file(c.dir.join("t.identities.json")).unwrap();
    // a decision set aside is still one per row, and can be cleared
    assert_eq!(decide("1", "L1", &[]).0, 0);
    assert!(!saved().contains("\"level\":\"L2\""));
    assert_eq!(run(&[t, "--identities", w, "--clear", "1"]).0, 0);
    assert!(!saved().contains("\"level\":\"L1\"") && saved().contains("\"level\":\"L5\""));
}

#[test]
fn only_the_user_changes_a_decision_of_the_user() {
    let c = case("actor");
    let t = c.dir.join("t.mzfeat");
    let t = t.to_str().unwrap();
    let decide =
        |level: &str, actor: &str| run(&[t, "--decide", "1", "--level", level, "--actor", actor]).0;
    assert_eq!(decide("L4", "agent"), 0);
    assert_eq!(decide("L3", "auto"), 0);
    assert_eq!(decide("L2", "user"), 0);
    let before = std::fs::read(c.dir.join("t.attrib.json")).unwrap();
    assert_eq!(decide("rejected", "agent"), 1);
    assert_eq!(run(&[t, "--clear", "1", "--actor", "auto"]).0, 1);
    assert_eq!(std::fs::read(c.dir.join("t.attrib.json")).unwrap(), before);
    assert_eq!(decide("L1", "user"), 0);
    assert_eq!(run(&[t, "--clear", "1"]).0, 0);
}

/// The options of `--from-sirius`: they need it, and a decision is another run. The reading itself is tested against a fake service in `sirius_read_tests.rs`.
#[test]
fn the_open_sirius_is_asked_only_with_from_sirius() {
    let c = case("ask");
    let t = c.dir.join("t.mzfeat");
    let t = t.to_str().unwrap();
    assert_eq!(run(&[t, "--port", "9"]).0, 2);
    assert_eq!(run(&[t, "--from-sirius", "--port", "x"]).0, 2);
    let both = ["--from-sirius", "--decide", "1", "--level", "L3"];
    assert_eq!(run(&[&[t], &both[..]].concat()).0, 2);
    // a port where nobody answers: SIRIUS is not open
    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = free.local_addr().unwrap().port().to_string();
    drop(free);
    let (code, out, err) = run(&[t, "--from-sirius", "--port", &port]);
    assert!(code == 6 && out.contains("err.sirius.closed"), "{out}{err}");
    assert!(err.contains("SIRIUS is not open on this computer"), "{err}");
}
