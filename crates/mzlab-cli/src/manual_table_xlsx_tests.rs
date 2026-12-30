//! A manual table exported through the command and through the MCP server.
use crate::cmd::mcp::{
    tests::{call, exit_of, server, text_of},
    Share,
};
use std::fs;

const TRACES: &str = r#"[{"name":"007","transitions":[{"rt":[0,1,2,3,4],"y":[0,1,4,1,0]}]}]"#;
const WINDOWS: &str = r#"[{"file":0,"tr":0,"a":0,"b":4,"baseline":"zero","label":"=α, β"}]"#;

fn run(root: &std::path::Path, out: &str, extra: &[&str]) -> crate::Outcome {
    let path = |name| root.join(name).display().to_string();
    let mut args = vec![
        "peak".into(),
        "table".into(),
        "--traces".into(),
        path("trace.json"),
        "--windows".into(),
        path("windows.json"),
        "--columns".into(),
        "state".into(),
        "--sums".into(),
        "--out".into(),
        path(out),
    ];
    args.extend(extra.iter().map(|x| x.to_string()));
    crate::execute(&args)
}

#[test]
fn workbook_matches_the_manual_table_through_cli_and_mcp() {
    let mut s = server("peak_xlsx", Share::Tables);
    s.peaks = true;
    fs::write(s.root.join("trace.json"), TRACES).unwrap();
    fs::write(s.root.join("windows.json"), WINDOWS).unwrap();
    let csv = run(&s.root, "table.csv", &[]);
    assert_eq!(csv.code, 0, "{}", csv.stderr);
    let doc = format!(r#"{{"columns":["state"],"windows":{WINDOWS}}}"#);
    let expected = mzlab_core::manint::table_text(TRACES, &doc, true).unwrap();
    assert_eq!(
        fs::read_to_string(s.root.join("table.csv")).unwrap(),
        expected
    );
    let json = run(&s.root, "table.json", &["--json"]);
    assert_eq!(json.code, 0, "{}", json.stderr);
    assert_eq!(
        fs::read_to_string(s.root.join("table.json")).unwrap(),
        super::super::one::csv_to_json(&expected)
    );
    let out = run(&s.root, "table.XLSX", &[]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.is_empty());
    let bytes = fs::read(s.root.join("table.XLSX")).unwrap();
    let parts = mzlab_core::zip::unzip_stored(&bytes).unwrap();
    let (_, sheet) = parts
        .iter()
        .find(|(path, _)| path == "xl/worksheets/sheet1.xml")
        .unwrap();
    let xml = std::str::from_utf8(sheet).unwrap();
    assert!(xml.contains(">007</t>") && xml.contains(">=α, β</t>") && !xml.contains("<f>"));
    assert!(xml.contains(">state</t>") && xml.contains(">forced</t>"));
    assert!(xml.contains("<c r=\"F2\"><v>360</v>") && xml.contains("<c r=\"F3\"><v>360</v>"));
    // The stdio server changes to its root. The in-process handler needs an explicit relative path.
    let args = r#"{"flags":{"traces":["trace.json"],"windows":"windows.json","columns":"state","sums":true,"out":"./mcp.xlsx"}}"#;
    let reply = call(&mut s, "peak_table", args);
    assert_eq!(exit_of(&reply), 0.0, "{}", text_of(&reply));
    assert!(text_of(&reply).contains("xlsx"));
    assert_eq!(fs::read(s.root.join("mcp.xlsx")).unwrap(), bytes);
}

#[test]
fn rejected_workbook_requests_leave_the_destination_intact() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("trace.json"), TRACES).unwrap();
    fs::write(root.join("windows.json"), WINDOWS).unwrap();
    let path = root.join("table.xlsx");
    fs::write(&path, "original").unwrap();
    assert_eq!(run(root, "table.xlsx", &["--shifts"]).code, 2);
    let same = path.display().to_string();
    let conflict = [
        "peak",
        "table",
        "--traces",
        "trace.json",
        "--windows",
        &same,
        "--out",
        &same,
    ];
    assert_eq!(crate::execute(&conflict.map(String::from)).code, 2);
    fs::write(root.join("windows.json"), "invalid").unwrap();
    assert_ne!(run(root, "table.xlsx", &[]).code, 0);
    assert_eq!(fs::read_to_string(path).unwrap(), "original");
}
