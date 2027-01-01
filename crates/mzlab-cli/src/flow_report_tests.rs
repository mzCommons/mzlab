//! `mzlab-cli flow report` on a run of the synthetic identification fixture: same bytes twice, and a byte changed in an input changes the SHA-256 reported.

use crate::flow::run_plan;
use mzlab_core::json::parse;

const PLAN: &str = r#"{"format":"mzflow/2","inputs":[{"name":"q.mgf","type":"spectra"},{"name":"lib.msp","type":"library"}],"steps":[
{"id":"m","step":"spectra.match@1","in":{"query":"file:q.mgf","library":"file:lib.msp"}}]}"#;

fn report(dir: &std::path::Path) -> String {
    let work = dir.join("work");
    let (_, prov) = run_plan(PLAN.as_bytes(), dir, &work, 1, None).unwrap();
    std::fs::write(work.join("prov.json"), prov).unwrap();
    crate::flow_report::report(&work).unwrap()
}

fn sha_of(text: &str, name: &str) -> String {
    let v = parse(text.as_bytes()).unwrap();
    let all = [
        v.get("inputs").unwrap().arr(),
        v.get("lists").unwrap().arr(),
    ]
    .concat();
    let f = all
        .iter()
        .find(|f| f.get("name").unwrap().str() == Some(name))
        .unwrap();
    f.get("sha256").unwrap().str().unwrap().to_string()
}

#[test]
fn the_report_is_stable_and_follows_the_inputs() {
    let dir = crate::flow_ident_tests::fixture("corsa");
    let a = report(&dir);
    // reading the same folder again gives the same bytes
    assert_eq!(a, crate::flow_report::report(&dir.join("work")).unwrap());
    assert_eq!(sha_of(&a, "q.mgf"), sha_of(&report(&dir), "q.mgf"));
    let v = parse(a.as_bytes()).unwrap();
    assert_eq!(v.get("schema").unwrap().str(), Some("run-report/2"));
    assert_eq!(
        v.get("steps").unwrap().arr()[0]
            .get("status")
            .unwrap()
            .str(),
        Some("ok")
    );
    let mut q = std::fs::read(dir.join("q.mgf")).unwrap();
    q[0] ^= 1;
    std::fs::write(dir.join("q.mgf"), q).unwrap();
    // the library keeps its hash, the changed query does not
    let b = report(&dir);
    assert_ne!(sha_of(&a, "q.mgf"), sha_of(&b, "q.mgf"));
    assert_eq!(sha_of(&a, "lib.msp"), sha_of(&b, "lib.msp"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_report_and_command_follow_the_contract() {
    let run = |a: &[&str]| crate::execute(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    for a in [
        &["flow", "report", "/nonexistent/run"][..],
        &["flow", "report", "/nonexistent/run", "--json"],
    ] {
        let o = run(a);
        assert_eq!(o.code, 4, "{a:?}: {}", o.stderr);
        let t = String::from_utf8(o.stdout).unwrap();
        assert!(
            t.starts_with("{\"schema\":\"error/1\"") && t.ends_with('\n'),
            "{t}"
        );
    }
    assert_eq!(run(&["flow", "report", "a", "--bogus"]).code, 2);
    let dir = std::env::temp_dir().join(format!("mzlab-cmdjson-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let plan = dir.join("plan.json");
    std::fs::write(&plan, PLAN).unwrap();
    let p = plan.to_str().unwrap();
    let text = String::from_utf8(run(&["flow", "command", p]).stdout).unwrap();
    let o = run(&["flow", "command", p, "--json"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["schema"], "flowcommand/1");
    assert_eq!(v["script"], text.as_str());
    std::fs::remove_dir_all(dir).ok();
}

/// A successful report is one document with exactly one trailing newline, on stdout and in the `--out` file.
#[test]
fn a_report_ends_with_exactly_one_newline() {
    let dir = crate::flow_ident_tests::fixture("onenl");
    let _ = report(&dir);
    let w = dir.join("work");
    let w = w.to_str().unwrap();
    let run = |a: &[&str]| crate::execute(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    let o = run(&["flow", "report", w]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let t = String::from_utf8(o.stdout).unwrap();
    assert!(t.starts_with("{\"schema\":\"run-report/2\""), "{t}");
    assert!(t.ends_with('\n') && !t.ends_with("\n\n"));
    let file = dir.join("r.json");
    let o = run(&["flow", "report", w, "--out", file.to_str().unwrap()]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(o.stdout.is_empty());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), t);
    let bad = run(&["flow", "report", w, "--out", "/nonexistent/dir/r.json"]);
    assert_eq!(bad.code, 6, "{}", bad.stderr);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_run_folder_with_a_table_report_of_the_old_format_is_refused() {
    let dir = crate::flow_ident_tests::fixture("corsa_old");
    report(&dir);
    let work = dir.join("work");
    std::fs::write(work.join("t.json"), br#"{"schema":"report/1","righe":4}"#).unwrap();
    let e = crate::flow_report::report(&work).unwrap_err();
    assert_eq!(e.key, "err.flow.format.reportOld");
}

#[test]
fn a_reviewed_ms2_action_becomes_an_inclusion_list() {
    let run = |a: &[&str]| crate::execute(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    let data = |n: &str| {
        format!(
            "{}/../../tests/data/flow_reports/{n}",
            env!("CARGO_MANIFEST_DIR")
        )
    };
    let (request, result) = (data("follow_request.json"), data("follow_result.json"));
    let list = std::fs::read_to_string(data("follow_msms.csv")).unwrap();
    // from the request, or from the report saved and read before
    for a in [
        &[
            "flow",
            "report",
            &request,
            "--inputs",
            "--inclusion",
            "msms",
        ][..],
        &["flow", "report", &request, "--inclusion", "msms"],
        &["flow", "report", &result, "--inclusion", "msms"],
    ] {
        let o = run(a);
        assert_eq!(o.code, 0, "{}", o.stderr);
        assert_eq!(
            String::from_utf8(o.stdout).unwrap().trim_end(),
            list.trim_end()
        );
    }
    // a request file is a request with or without --inputs
    let (with, without) = (
        run(&["flow", "report", &request, "--inputs"]),
        run(&["flow", "report", &request]),
    );
    assert_eq!((with.code, without.code), (0, 0), "{}", without.stderr);
    assert_eq!(with.stdout, without.stdout);
    let o = run(&["flow", "report", &result, "--inclusion", "solvent"]);
    assert_ne!(o.code, 0);
    let t = String::from_utf8(o.stdout).unwrap();
    assert!(
        t.contains("err.flow.followUp.ms2") && t.contains("solvent"),
        "{t}"
    );
    assert_eq!(run(&["flow", "report", &result, "--inclusion"]).code, 2);
}

/// `flow report RUNDIR --sheet BOOK.xlsx` writes the workbook of the engine for that run, with the defaults of this build's step registry.
#[test]
fn the_sheet_of_a_run_folder_is_the_workbook_of_the_engine() {
    let dir = crate::flow_ident_tests::fixture("foglio");
    let text = report(&dir);
    let (work, book) = (dir.join("work"), dir.join("m.xlsx"));
    let (w, b) = (work.to_str().unwrap(), book.to_str().unwrap());
    let run = |a: &[&str]| crate::execute(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    let o = run(&["flow", "report", w, "--sheet", b]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(o.stdout.is_empty());
    let registry = mzlab_core::step::json::registry_json(&crate::flow::steps());
    let reg = Some(registry.as_bytes());
    let want =
        mzlab_feat::methods::sheets::methods_workbook(text.as_bytes(), None, reg, None).unwrap();
    assert_eq!(std::fs::read(&book).unwrap(), want);
    // the same sheets as JSON, on stdout
    let o = run(&["flow", "report", w, "--tables"]);
    let want =
        mzlab_feat::methods::sheets::methods_tables(text.as_bytes(), None, reg, None).unwrap();
    assert_eq!(
        (o.code, String::from_utf8(o.stdout).unwrap()),
        (0, want + "\n")
    );
    // the record of a real run names steps of this registry, so every parameter row knows where its value comes from
    let sheets =
        mzlab_feat::methods::sheets::methods_sheets(text.as_bytes(), None, reg, None).unwrap();
    let sources: Vec<String> = sheets[0]
        .rows
        .iter()
        .skip(1)
        .map(|r| match &r[10] {
            mzlab_core::xlsx::Cell::Word(s) => s.clone(),
            _ => String::new(),
        })
        .collect();
    assert!(!sources.is_empty(), "no parameter row");
    assert!(
        sources.iter().all(|s| !s.is_empty()),
        "a parameter with no source: {sources:?}"
    );
    assert!(
        sources.iter().any(|s| s == "default"),
        "no default value: {sources:?}"
    );
    // the workbook is the run folder alone, and names its own file
    for a in [
        &["flow", "report", w, "--sheet", b, "--inputs"][..],
        &["flow", "report", w, "--sheet", b, "--out", b],
        &["flow", "report", w, "--samples", b],
        &["flow", "report", w, "--sheet"],
        &["flow", "report", w, "--sheet", b, "--tables"],
        &["flow", "report", w, "--tables", "--inputs"],
    ] {
        assert_eq!(run(a).code, 2, "{a:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The table that carries the products is the one of the step `tp.link`: the workbook finds it by the instance of that step, and a run without
/// it has no product sheet at all.
#[test]
fn the_products_of_the_workbook_come_from_the_table_of_the_link_step() {
    let with = r#"{"schema":"run-report/2","steps":[
      {"instance":"det","step":"features.detect@3"},{"instance":"lnk","step":"tp.link@2"},{"instance":"pil","step":"tp.pillars@1"}]}"#;
    assert_eq!(crate::flow_report::linked(with).as_deref(), Some("lnk"));
    let without =
        r#"{"schema":"run-report/2","steps":[{"instance":"det","step":"features.detect@3"}]}"#;
    assert_eq!(crate::flow_report::linked(without), None);
    // a record that is not a run report at all, and one whose steps are not an array: no table, no sheet, no error
    assert_eq!(crate::flow_report::linked("{}"), None);
    assert_eq!(crate::flow_report::linked("not json"), None);
}

#[test]
fn a_previous_step_in_the_same_folder_does_not_add_rows() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path();
    let annot = br#"{"format":"annot/1","rows":[{"level":"2a"}]}"#;
    let old = path.join("old.json");
    std::fs::write(&old, annot).unwrap();
    std::fs::write(path.join("current.json"), annot).unwrap();
    std::fs::write(path.join("prov.json"), br#"{"schema":"prov/1","entity":{"file:old.json":{"label":"old.json"},"current.annot":{"label":"current.json"}},"activity":{"current":{"step":"annot.level@1","generated":["current.annot"]}}}"#).unwrap();
    let table = r#"{"schema":"report/2","rows":3}"#;
    std::fs::write(path.join("report.json"), table).unwrap();
    let report = crate::flow_report::report(path).unwrap();
    assert!(report.contains(&format!(r#""report":{table}"#)));
    assert!(report.contains(r#""levels":{"files":1,"rows":1,"#));
    assert_eq!(std::fs::read(old).unwrap(), annot);
}

#[test]
fn the_options_of_a_library_revision_say_they_need_lib() {
    for option in ["--old-lib", "--in", "--search"] {
        let args = ["flow", "report", "run", option, "x"].map(String::from);
        let o = crate::execute(&args);
        assert_eq!(o.code, 2, "{option}");
        assert!(o.stderr.contains("with --lib"), "{}", o.stderr);
    }
}
