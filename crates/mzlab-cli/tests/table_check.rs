//! Exercise the real CLI and the catalog-generated MCP tool with the same synthetic
//! table. The molecules route supplies the reference bytes, including source cells.

use mzlab_core::molecules::route;
use serde_json::{json, Value};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

const CLI: &str = env!("CARGO_BIN_EXE_mzlab-cli");

fn call(root: &Path, file: &str, ppm: Option<f64>, code: i32) -> String {
    let mut cli = Command::new(CLI);
    cli.current_dir(root)
        .args(["table", "check", file, "--json"]);
    let mut args = json!({"args":[file]});
    if let Some(value) = ppm {
        cli.arg("--ppm").arg(value.to_string());
        args["flags"] = json!({"ppm":value.to_string()});
    }
    let out = cli.output().unwrap();
    assert_eq!(out.status.code(), Some(code), "{out:?}");
    let report = String::from_utf8(out.stdout).unwrap();
    let mut server = Command::new(CLI)
        .args(["mcp", "--share", "tables", "--root"])
        .arg(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let request = json!({"jsonrpc":"2.0","id":1,"method":"tools/call",
        "params":{"name":"table_check","arguments":args}});
    writeln!(server.stdin.take().unwrap(), "{request}").unwrap();
    let result = server.wait_with_output().unwrap();
    assert!(result.status.success());
    let reply: Value = serde_json::from_slice(&result.stdout).unwrap();
    let answer = &reply["result"];
    assert_eq!(answer["_meta"]["mzlab"]["exit_code"], code, "{reply}");
    assert_eq!(answer["isError"], code != 0);
    let text = answer["content"][0]["text"].as_str().unwrap();
    if code == 0 {
        assert_eq!(report, format!("{text}\n"));
    } else {
        let doc: Value = serde_json::from_str(&report).unwrap();
        let mcp: Value = serde_json::from_str(text).unwrap();
        assert_eq!(doc["schema"], "error/1");
        assert_eq!(doc["error_key"], mcp["error_key"]);
    }
    report
}

#[test]
fn the_cli_and_mcp_return_the_molecules_report() {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("input.csv");
    let row = "name;formula;ion;RT;mz\nExample;C3H8O;[M−H]−;1,5;";
    let seed = route("check_assignments", &json!({"csv":row}).to_string()).unwrap();
    let expected = serde_json::from_str::<Value>(&seed).unwrap()["rows"][0]["calculated_mz"]
        .as_f64()
        .unwrap();
    let csv = format!(
        "{row}{}\n",
        (expected * 1.00001).to_string().replace('.', ",")
    );
    std::fs::write(&file, &csv).unwrap();
    for ppm in [None, Some(12.5)] {
        let mut req = json!({"csv":csv});
        if let Some(value) = ppm {
            req["ppm"] = json!(value);
        }
        let want = route("check_assignments", &req.to_string()).unwrap();
        let got = call(root.path(), "input.csv", ppm, 0);
        assert_eq!(got, format!("{want}\n"));
        assert_eq!(got.contains("mass_error"), ppm.is_none());
    }
    assert!(call(root.path(), "input.csv", Some(-1.), 2).contains("err.subxic.ppm"));
    let overwrite = Command::new(CLI)
        .args(["table", "check"])
        .arg(&file)
        .arg("--out")
        .arg(&file)
        .output()
        .unwrap();
    assert!(!overwrite.status.success());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), csv);
    std::fs::write(file, "name\nExample\n").unwrap();
    assert!(call(root.path(), "input.csv", None, 1).contains("error.molecules.noColumn"));
}

#[test]
fn pasted_rows_can_be_saved_without_mixing_output_streams() {
    let dir = tempfile::tempdir().unwrap();
    let csv = "name\tformula\tion\tmz\nExample\tCH4\t[M+H]+\tunknown\n";
    let mut child = Command::new(CLI)
        .current_dir(dir.path())
        .args(["table", "check", "-", "--json", "--out", "report.json"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(csv.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    assert!(out.stdout.is_empty());
    let saved = std::fs::read_to_string(dir.path().join("report.json")).unwrap();
    let report = route("check_assignments", &json!({"csv":csv}).to_string()).unwrap();
    assert_eq!(saved, format!("{report}\n"));
    assert!(saved.contains("invalid_mz"));
}
