//! The MCP server without a process: the lines of JSON-RPC go through `rpc::handle`. The tools are the commands of the table, paths stay in the
//! root, the sharing level limits what a result carries, and every call is logged with the SHA-256 of its payload.

use mzlab_core::budget::sha256_hex;
use mzlab_core::json::{parse, Value};

use super::tools::{tool_entries, NOT_TOOLS};
use super::{rpc, Server, Share};

pub(crate) fn server(tag: &str, share: Share) -> Server {
    let dir = std::env::temp_dir().join(format!("mzlab_mcp_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let root = dir.canonicalize().unwrap();
    Server {
        log: super::log::McpLog::new(&root),
        root,
        share,
        peaks: false,
    }
}

pub(crate) fn ask(s: &mut Server, line: &str) -> Value {
    parse(rpc::handle(s, line).expect("an answer").as_bytes()).unwrap()
}

/// `tools/call` of `tool` with `args` (JSON text): the `result` member.
pub(crate) fn call(s: &mut Server, tool: &str, args: &str) -> Value {
    let line = format!(
        r#"{{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{{"name":"{tool}","arguments":{args}}}}}"#
    );
    ask(s, &line).get("result").expect("a result").clone()
}

pub(crate) fn text_of(r: &Value) -> String {
    r.get("content")
        .unwrap()
        .at(0)
        .unwrap()
        .get("text")
        .unwrap()
        .str()
        .unwrap()
        .to_string()
}

pub(crate) fn exit_of(r: &Value) -> f64 {
    r.get("_meta")
        .unwrap()
        .get("mzlab")
        .unwrap()
        .get("exit_code")
        .unwrap()
        .f64()
        .unwrap()
}

#[test]
fn the_tools_are_the_commands_of_the_table() {
    let o = crate::execute(&["mcp".into(), "--list-tools".into(), "--json".into()]);
    assert_eq!(o.code, 0);
    let doc = parse(&o.stdout).unwrap();
    let names: Vec<&str> = doc
        .get("tools")
        .unwrap()
        .arr()
        .iter()
        .map(|t| t.get("name").unwrap().str().unwrap())
        .collect();
    let mut want: Vec<String> = tool_entries().map(|e| e.name.replace(' ', "_")).collect();
    want.extend(["plan_propose", "plan_review", "plan_execute", "read_output"].map(String::from));
    assert_eq!(names, want);
    // every command is a tool unless the list says why not, and the list names only commands of the table
    for n in NOT_TOOLS {
        assert!(crate::cmd::entries().any(|e| e.name == *n), "{n}");
    }
    for e in crate::cmd::entries().filter(|e| !NOT_TOOLS.contains(&e.name)) {
        assert!(
            names.contains(&e.name.replace(' ', "_").as_str()),
            "{}",
            e.name
        );
    }
    for t in doc.get("tools").unwrap().arr() {
        assert!(t.get("inputSchema").is_some() && t.get("description").is_some());
    }
    // no tool can run a plan but plan_execute, none reads a scan, none uses the network
    for gone in [
        "flow_run",
        "spectrum_get",
        "raw_scan",
        "db_normative_build",
        "mcp",
    ] {
        assert!(!names.contains(&gone), "{gone}");
    }
}

#[test]
fn the_protocol_answers_and_a_notification_does_not() {
    let mut s = server("proto", Share::Summary);
    let v = ask(
        &mut s,
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#,
    );
    let r = v.get("result").unwrap();
    assert_eq!(r.get("protocolVersion").unwrap().str(), Some("2025-06-18"));
    assert!(r.get("capabilities").unwrap().get("tools").is_some());
    assert!(rpc::handle(
        &mut s,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#
    )
    .is_none());
    let mut code = |line: &str| {
        ask(&mut s, line)
            .get("error")
            .unwrap()
            .get("code")
            .unwrap()
            .f64()
            .unwrap()
    };
    assert_eq!(code("not json"), -32700.0);
    assert_eq!(
        code(r#"{"jsonrpc":"2.0","id":2,"method":"resources/list"}"#),
        -32601.0
    );
    assert_eq!(
        code(
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"no_such","arguments":{}}}"#
        ),
        -32602.0
    );
    let l = ask(&mut s, r#"{"jsonrpc":"2.0","id":4,"method":"tools/list"}"#);
    assert!(l.get("result").unwrap().get("tools").unwrap().arr().len() > 100);
}

#[test]
fn a_tool_gives_the_json_and_the_exit_code_of_the_command() {
    let mut s = server("same", Share::Tables);
    let r = call(&mut s, "flow_steps", r#"{"flags":{"compact":true}}"#);
    let direct = crate::execute(&[
        "flow".into(),
        "steps".into(),
        "--compact".into(),
        "--json".into(),
    ]);
    assert_eq!(
        text_of(&r).trim_end().as_bytes(),
        String::from_utf8(direct.stdout)
            .unwrap()
            .trim_end()
            .as_bytes()
    );
    assert_eq!(r.get("isError").unwrap().bool(), Some(false));
    assert_eq!(exit_of(&r), 0.0);
    // a failure is a tool error carrying the error/1 and the exit code of the shell
    let r = call(&mut s, "flow_check", r#"{"args":["missing-plan.json"]}"#);
    assert_eq!(r.get("isError").unwrap().bool(), Some(true));
    let e = parse(text_of(&r).as_bytes()).unwrap();
    assert_eq!(e.get("schema").unwrap().str(), Some("error/1"));
    assert_eq!(e.get("code").unwrap().f64().unwrap(), exit_of(&r));
    assert_eq!(exit_of(&r), 4.0);
}

#[test]
fn a_path_outside_the_root_is_a_usage_error() {
    let mut s = server("paths", Share::Summary);
    let outside = std::env::temp_dir().join(format!("mzlab_mcp_out_{}", std::process::id()));
    std::fs::create_dir_all(&outside).unwrap();
    let mut bad = vec![
        "../x.json".to_string(),
        "a/../../x.json".into(),
        outside.join("p.json").to_string_lossy().into_owned(),
        "-".into(),
    ];
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&outside, s.root.join("link")).unwrap();
        bad.push("link/p.json".into());
    }
    for p in &bad {
        for (tool, args) in [
            ("flow_check", format!(r#"{{"args":["{p}"]}}"#)),
            (
                "flow_check",
                format!(r#"{{"args":["plan.json"],"flags":{{"cache":"{p}"}}}}"#),
            ),
            ("read_output", format!(r#"{{"path":"{p}"}}"#)),
        ] {
            let r = call(&mut s, tool, &args);
            assert_eq!(r.get("isError").unwrap().bool(), Some(true), "{p} {tool}");
            assert_eq!(exit_of(&r), 2.0, "{p} {tool}");
        }
    }
    let r = call(&mut s, "read_output", r#"{"path":"../x.csv"}"#);
    let e = parse(text_of(&r).as_bytes()).unwrap();
    assert_eq!(
        e.get("error_key").unwrap().str(),
        Some("err.mcp.path.outside")
    );
}

#[test]
fn the_level_of_sharing_limits_what_a_result_carries() {
    let steps = |share| {
        let mut s = server("share", share);
        text_of(&call(&mut s, "flow_steps", "{}"))
    };
    let none = parse(steps(Share::None).as_bytes()).unwrap();
    assert_eq!(none.get("digest").unwrap().bool(), Some(true));
    assert!(none.get("head").is_none(), "no row at none");
    assert!(
        none.get("counts")
            .unwrap()
            .get("items")
            .unwrap()
            .f64()
            .unwrap()
            > 20.0
    );
    assert!(!steps(Share::None).contains("import.raw"));
    let summary = parse(steps(Share::Summary).as_bytes()).unwrap();
    let head = summary
        .get("head")
        .unwrap()
        .get("items")
        .unwrap()
        .arr()
        .len();
    // the first rows only, as many as fit the 32 KB the summary promises (the rows of the step catalog are about 4 KB each)
    assert!((1..=10).contains(&head), "{head} rows");
    assert!(steps(Share::Summary).len() <= super::share::SUMMARY_CAP);
    assert_eq!(summary.get("truncated").is_some(), head < 10);
    assert_eq!(summary.get("sha256"), none.get("sha256"));
    let tables = parse(steps(Share::Tables).as_bytes()).unwrap();
    assert_eq!(
        tables.arr().len() as f64,
        none.get("counts")
            .unwrap()
            .get("items")
            .unwrap()
            .f64()
            .unwrap()
    );
}

#[test]
fn read_output_follows_the_level_and_never_returns_raw_files() {
    let csv = "mz,area\n100.1,5\n100.2,6\n100.3,7\n";
    for (share, rows) in [(Share::None, 0), (Share::Summary, 4), (Share::Tables, 4)] {
        let mut s = server("read", share);
        std::fs::write(s.root.join("t.csv"), csv).unwrap();
        let r = call(&mut s, "read_output", r#"{"path":"t.csv"}"#);
        let t = text_of(&r);
        assert_eq!(t.contains("100.2"), rows > 0, "{share:?}");
        if share == Share::None {
            let d = parse(t.as_bytes()).unwrap();
            assert_eq!(d.get("lines").unwrap().f64(), Some(4.0));
            assert_eq!(
                d.get("sha256").unwrap().str(),
                Some(sha256_hex(csv.as_bytes()).as_str())
            );
        }
    }
    let mut s = server("raw", Share::Tables);
    for f in ["s.mzML", "s.raw", "s.wiff", "s.d"] {
        std::fs::write(s.root.join(f), "<mzML/>").unwrap();
        let r = call(&mut s, "read_output", &format!(r#"{{"path":"{f}"}}"#));
        let e = parse(text_of(&r).as_bytes()).unwrap();
        assert_eq!(
            e.get("error_key").unwrap().str(),
            Some("err.mcp.read.kind"),
            "{f}"
        );
    }
}

#[test]
fn every_call_and_payload_is_in_the_log_with_its_hash() {
    let mut s = server("log", Share::Summary);
    let r = call(&mut s, "flow_steps", r#"{"flags":{"compact":true}}"#);
    let text = text_of(&r);
    let log = std::fs::read_to_string(s.root.join("mcp-log.jsonl")).unwrap();
    let lines: Vec<Value> = log.lines().map(|l| parse(l.as_bytes()).unwrap()).collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].get("schema").unwrap().str(), Some("llmlog/1"));
    assert_eq!(lines[0].get("ev").unwrap().str(), Some("tool_call_start"));
    assert_eq!(lines[1].get("ev").unwrap().str(), Some("tool_call_end"));
    let end = parse(lines[1].get("json").unwrap().str().unwrap().as_bytes()).unwrap();
    assert_eq!(
        end.get("sha256").unwrap().str(),
        Some(sha256_hex(text.as_bytes()).as_str())
    );
    assert_eq!(end.get("bytes").unwrap().f64(), Some(text.len() as f64));
}

/// `sample_table` reads real files: its file names are resolved against `--root`, as for every other file argument.
#[test]
fn sample_table_files_resolve_in_root() {
    let mut s = server("sample_table", Share::Tables);
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../mzlab/web/esempi/MRM-Std-0.6ppm.mzML");
    std::fs::copy(&src, s.root.join("a.mzML")).unwrap();
    let r = call(&mut s, "sample_table", r#"{"args":["a.mzML"]}"#);
    assert_eq!(exit_of(&r), 0.0, "{}", text_of(&r));
}

/// `mcp --config`: the text that registers this program, for Claude Desktop and Claude Code, and the same parts as `mcp-config/1`.
#[test]
fn config_prints_the_registration_for_both_clients_and_starts_nothing() {
    let run = |a: &[&str]| crate::execute(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    let out = |o: crate::Outcome| {
        assert_eq!(o.code, 0, "{}", o.stderr);
        String::from_utf8(o.stdout).unwrap()
    };
    let d = out(run(&[
        "mcp", "--config", "desktop", "--root", "/work", "--share", "tables",
    ]));
    let v: serde_json::Value = serde_json::from_str(&d).unwrap();
    let s = &v["mcpServers"]["mzlab"];
    assert_eq!(
        s["args"],
        serde_json::json!(["mcp", "--root", "/work", "--share", "tables"])
    );
    let exe = s["command"].as_str().unwrap().to_string();
    assert!(!exe.is_empty());
    // Claude Code: one `claude mcp add` line; a path with a space is one quoted word
    let c = out(run(&["mcp", "--config", "code", "--root", "/my work"]));
    assert_eq!(
        c,
        format!(
            "claude mcp add mzlab -- {} mcp --root '/my work' --share summary\n",
            super::config::quote(&exe)
        )
    );
    // --json: the parts, the same text
    let j = out(run(&[
        "mcp", "--config", "code", "--root", "/work", "--json",
    ]));
    let j: serde_json::Value = serde_json::from_str(&j).unwrap();
    assert_eq!(j["schema"], "mcp-config/1");
    assert_eq!(
        (
            j["client"].as_str(),
            j["root"].as_str(),
            j["share"].as_str()
        ),
        (Some("code"), Some("/work"), Some("summary"))
    );
    assert!(j["text"]
        .as_str()
        .unwrap()
        .starts_with("claude mcp add mzlab -- "));
    // the app program registers itself with `cli` first
    let via = super::config::text(
        "desktop",
        std::path::Path::new("/Apps/mzlab"),
        true,
        "/work",
        "summary",
        false,
    )
    .unwrap();
    let via: serde_json::Value = serde_json::from_str(&via).unwrap();
    assert_eq!(
        via["mcpServers"]["mzlab"]["args"],
        serde_json::json!(["cli", "mcp", "--root", "/work", "--share", "summary"])
    );
    // usage errors: unknown client, no root (exit 2, no server started: this call returned)
    assert_eq!(
        run(&["mcp", "--config", "other", "--root", "/work"]).code,
        2
    );
    assert_eq!(run(&["mcp", "--config", "code"]).code, 2);
}
