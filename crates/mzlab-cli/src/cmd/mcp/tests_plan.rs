//! The plan flow through MCP: propose, review (a `review_id`), execute. A plan or an input that changed after the review runs nothing, and a run
//! through the server leaves the same files as `flow run` on the same plan and inputs.

use mzlab_core::json::{parse, Value};

use super::tests::{ask, call, server, text_of};
use super::Share;
use crate::flow_run_tests::{fixture, folder, p};

/// A server whose root is the fixture folder (`data/` with three mzML files and `plan.json`); the plan as a JSON object.
fn setup(tag: &str) -> (super::Server, String) {
    let (dir, _) = fixture(tag);
    let mut s = server(tag, Share::Summary);
    s.root = dir.canonicalize().unwrap();
    s.log = super::log::McpLog::new(&s.root);
    let plan = std::fs::read_to_string(dir.join("plan.json")).unwrap();
    (s, plan)
}

fn review_id(r: &Value) -> String {
    let doc = parse(text_of(r).as_bytes()).unwrap();
    doc.get("review_id").unwrap().str().unwrap().to_string()
}

fn reviewed(s: &mut super::Server, plan: &str) -> String {
    let r = call(
        s,
        "plan_propose",
        &format!(r#"{{"name":"base","plan":{plan}}}"#),
    );
    assert_eq!(
        r.get("isError").unwrap().bool(),
        Some(false),
        "{}",
        text_of(&r)
    );
    let c = parse(text_of(&r).as_bytes()).unwrap();
    assert_eq!(c.get("schema").unwrap().str(), Some("flowcheck/1"));
    let r = call(s, "plan_review", r#"{"name":"base","inputs":["data"]}"#);
    assert_eq!(
        r.get("isError").unwrap().bool(),
        Some(false),
        "{}",
        text_of(&r)
    );
    let doc = parse(text_of(&r).as_bytes()).unwrap();
    assert_eq!(
        doc.get("flowdry").unwrap().get("schema").unwrap().str(),
        Some("flowdry/1")
    );
    review_id(&r)
}

#[test]
fn a_reviewed_plan_runs_and_leaves_the_bytes_of_flow_run() {
    let (mut s, plan) = setup("mcp_same");
    let id = reviewed(&mut s, &plan);
    assert_eq!(id.len(), 64);
    assert!(
        !s.root.join("runs/base/prov.json").exists(),
        "a review runs nothing"
    );
    let r = call(
        &mut s,
        "plan_execute",
        &format!(r#"{{"review_id":"{id}"}}"#),
    );
    assert_eq!(
        r.get("isError").unwrap().bool(),
        Some(false),
        "{}",
        text_of(&r)
    );
    let run = parse(text_of(&r).as_bytes()).unwrap();
    assert_eq!(run.get("schema").unwrap().str(), Some("flowrun/1"));
    // the same plan file and inputs through the shell
    let other = s.root.join("shell-run");
    let o = crate::flow_run_tests::flow_run(&[
        p(&s.root.join("plans/base.json")),
        "--in",
        p(&s.root.join("data")),
        "--out",
        p(&other),
    ]);
    assert_eq!(o.code, 0);
    let (a, b) = (folder(&s.root.join("runs/base")), folder(&other));
    assert!(a.iter().any(|(n, _)| n == "prov.json"));
    assert_eq!(a, b, "the files of the run are the same bytes");
}

#[test]
fn an_input_changed_after_the_review_is_stale_and_runs_nothing() {
    let (mut s, plan) = setup("mcp_stale");
    let id = reviewed(&mut s, &plan);
    let mut f = std::fs::OpenOptions::new()
        .append(true)
        .open(s.root.join("data/s_t010.mzML"))
        .unwrap();
    std::io::Write::write_all(&mut f, b"\n").unwrap();
    let r = call(
        &mut s,
        "plan_execute",
        &format!(r#"{{"review_id":"{id}"}}"#),
    );
    assert_eq!(r.get("isError").unwrap().bool(), Some(true));
    let e = parse(text_of(&r).as_bytes()).unwrap();
    assert_eq!(
        e.get("error_key").unwrap().str(),
        Some("err.mcp.review.stale")
    );
    assert_eq!(e.get("code").unwrap().f64(), Some(3.0));
    assert!(!s.root.join("runs/base").exists(), "nothing ran");
    // the plan itself changed: stale too; an id that was never given: unknown (exit 5)
    let (mut t, plan) = setup("mcp_stale2");
    let id = reviewed(&mut t, &plan);
    std::fs::write(
        t.root.join("plans/base.json"),
        plan.replace("gapfill", "gapfill "),
    )
    .unwrap();
    let r = call(
        &mut t,
        "plan_execute",
        &format!(r#"{{"review_id":"{id}"}}"#),
    );
    let e = parse(text_of(&r).as_bytes()).unwrap();
    assert_eq!(
        e.get("error_key").unwrap().str(),
        Some("err.mcp.review.stale")
    );
    let r = call(
        &mut t,
        "plan_execute",
        &format!(r#"{{"review_id":"{}"}}"#, "0".repeat(64)),
    );
    let e = parse(text_of(&r).as_bytes()).unwrap();
    assert_eq!(
        e.get("error_key").unwrap().str(),
        Some("err.mcp.review.unknown")
    );
    assert_eq!(e.get("code").unwrap().f64(), Some(5.0));
}

#[test]
fn flow_run_is_no_tool_and_a_plan_name_cannot_leave_the_plans_folder() {
    let (mut s, plan) = setup("mcp_names");
    let v = ask(
        &mut s,
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"flow_run","arguments":{}}}"#,
    );
    assert!(v.get("error").is_some());
    let r = call(
        &mut s,
        "plan_propose",
        &format!(r#"{{"name":"../evil","plan":{plan}}}"#),
    );
    assert_eq!(r.get("isError").unwrap().bool(), Some(true));
    assert!(!s.root.parent().unwrap().join("evil.json").exists());
    // a review of inputs outside the root is refused before anything is read
    let r = call(
        &mut s,
        "plan_review",
        r#"{"name":"base","inputs":["../data"]}"#,
    );
    assert_eq!(r.get("isError").unwrap().bool(), Some(true));
}

/// The root itself as the input: the log and the records the server writes between the review and the run are not inputs.
#[test]
fn a_review_of_the_whole_root_is_not_stale_at_once() {
    let (mut s, plan) = setup("mcp_root");
    for f in std::fs::read_dir(s.root.join("data")).unwrap() {
        let f = f.unwrap();
        std::fs::copy(f.path(), s.root.join(f.file_name())).unwrap();
    }
    let args = format!(r#"{{"name":"base","plan":{plan}}}"#);
    call(&mut s, "plan_propose", &args);
    let one = review_id(&call(
        &mut s,
        "plan_review",
        r#"{"name":"base","inputs":["."]}"#,
    ));
    let two = review_id(&call(
        &mut s,
        "plan_review",
        r#"{"name":"base","inputs":["."]}"#,
    ));
    assert_eq!(one, two);
    // a data file that changes still changes the id
    std::fs::write(s.root.join("new.csv"), "a\n").unwrap();
    let three = review_id(&call(
        &mut s,
        "plan_review",
        r#"{"name":"base","inputs":["."]}"#,
    ));
    assert_ne!(one, three);
}
