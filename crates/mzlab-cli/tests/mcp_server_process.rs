//! `mzlab-cli mcp` through the real binary: a file named without its folder is read from `--root`, not from where the client started the program,
//! and no tool reads the standard input, which carries the requests.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

/// The answers of a server started in `start` to the calls `(tool, arguments)`, one line each.
fn answers(start: &Path, root: &str, calls: &[(&str, &str)]) -> Vec<String> {
    let mut c = Command::new(env!("CARGO_BIN_EXE_mzlab-cli"))
        .args(["mcp", "--root", root, "--share", "tables"])
        .current_dir(start)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut requests = c.stdin.take().unwrap();
    for (tool, args) in calls {
        writeln!(
            requests,
            r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"{tool}","arguments":{args}}}}}"#
        )
        .unwrap();
    }
    drop(requests);
    let out = c.wait_with_output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    text.lines().map(String::from).collect()
}

fn folder(tag: &str) -> std::path::PathBuf {
    let base = std::env::temp_dir().join(format!("mzlab_mcp_{tag}_{}", std::process::id()));
    std::fs::create_dir_all(base.join("root")).unwrap();
    std::fs::create_dir_all(base.join("start")).unwrap();
    base
}

#[test]
fn a_relative_file_in_a_value_is_one_of_the_root() {
    let base = folder("cwd");
    std::fs::write(base.join("root/in.smi"), "CCO").unwrap();
    std::fs::write(base.join("start/in.smi"), "CCC").unwrap();
    let args = r#"{"args":["in.smi"],"flags":{"sub":"CO"}}"#;
    let a = answers(&base.join("start"), "../root", &[("mol_search", args)]);
    std::fs::remove_dir_all(&base).ok();
    assert!(a[0].contains(r#"\"hits\":[{\"i\":0"#), "{a:?}");
}

/// These two read their list from the standard input when no file is named: they took the next request as their input and never answered.
#[test]
fn a_tool_without_arguments_does_not_take_the_next_request() {
    let base = folder("stdin");
    let calls = [
        ("sample_table", "{}"),
        ("sample_vars", "{}"),
        (
            "ion_mz",
            r#"{"args":["C6H12O6"],"flags":{"adduct":"[M+H]+"}}"#,
        ),
    ];
    let a = answers(&base.join("start"), "../root", &calls);
    std::fs::remove_dir_all(&base).ok();
    assert_eq!(a.len(), 3, "{a:?}");
    assert!(a[0].contains("not available through MCP"), "{}", a[0]);
    assert!(a[1].contains("not available through MCP"), "{}", a[1]);
    assert!(a[2].contains(r#""isError":false"#), "{}", a[2]);
}

#[test]
fn a_line_of_max_line_plus_newline_does_not_swallow_the_next_request() {
    let base = folder("maxline");
    let mut c = Command::new(env!("CARGO_BIN_EXE_mzlab-cli"))
        .args(["mcp", "--root", "../root", "--share", "tables"])
        .current_dir(base.join("start"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut req = c.stdin.take().unwrap();
    let max_line = 8 * 1024 * 1024;
    let prefix = br#"{"jsonrpc":"2.0","id":1,"method":"ping","pad":""#;
    let suffix = b"\"}\n";
    req.write_all(prefix).unwrap();
    req.write_all(&vec![b'a'; max_line - prefix.len() - suffix.len() + 1])
        .unwrap();
    req.write_all(suffix).unwrap();
    req.write_all(b"{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"ping\"}\n")
        .unwrap();
    drop(req);
    let out = c.wait_with_output().unwrap();
    std::fs::remove_dir_all(&base).ok();
    let text = String::from_utf8(out.stdout).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2, "{text}");
    assert!(lines[0].contains("too large"), "{}", lines[0]);
    assert!(lines[1].contains(r#""id":2"#), "{}", lines[1]);
}

#[test]
fn invalid_utf8_inside_json_string_is_parse_error_and_server_continues() {
    let base = folder("badutf8");
    let mut c = Command::new(env!("CARGO_BIN_EXE_mzlab-cli"))
        .args(["mcp", "--root", "../root", "--share", "tables"])
        .current_dir(base.join("start"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut req = c.stdin.take().unwrap();
    req.write_all(b"{\"jsonrpc\":\"2.0\",\"id\":4,\"method\":\"tools/call\",\"params\":{\"name\":\"ion_mz\",\"arguments\":{\"args\":[\"C6H12O6\xff\"]}}}\n").unwrap();
    req.write_all(b"{\"jsonrpc\":\"2.0\",\"id\":5,\"method\":\"ping\"}\n")
        .unwrap();
    drop(req);
    let out = c.wait_with_output().unwrap();
    std::fs::remove_dir_all(&base).ok();
    let text = String::from_utf8(out.stdout).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2, "{text}");
    assert!(lines[0].contains("-32700"), "{}", lines[0]);
    assert!(lines[1].contains(r#""id":5"#), "{}", lines[1]);
}
