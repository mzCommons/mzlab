//! A molfile drawn without a title must survive a round trip through the
//! parent card and BioTransformer export, including input on stdin and MCP.

use serde_json::{json, Value};
use std::io::Write;
use std::process::{Command, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_mzlab-cli");

fn reply(args: &[&str], input: &[u8]) -> Value {
    let mut child = Command::new(BIN)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    let result = child.wait_with_output().unwrap();
    assert!(result.status.success(), "{args:?}: {result:?}");
    serde_json::from_slice(&result.stdout).unwrap()
}

#[test]
fn empty_title_keeps_the_header_aligned() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("demo.mol");
    let path = file.to_str().unwrap();
    let draw = Command::new(BIN)
        .args(["mol", "draw", "CCC", "--format", "molfile", "--out", path])
        .output()
        .unwrap();
    assert!(draw.status.success(), "{draw:?}");
    let mol = std::fs::read_to_string(&file).unwrap();
    assert_eq!(mol.lines().next(), Some(""));

    let parent = reply(&["mol", "parent", path, "--json"], b"");
    assert_eq!(parent["schema"], "parent/1");
    assert_eq!(parent["formula"], "C3H8");
    assert_eq!(parent["name"], "");
    assert_eq!(
        reply(&["mol", "parent", "-", "--json"], mol.as_bytes()),
        parent
    );
    let biot = reply(&["mol", "biot", path, "--json"], b"");
    assert_eq!(biot["schema"], "biot-input/1");
    assert_eq!(biot["smiles"], parent["smiles"]);
    assert_eq!(reply(&["mol", "biot", "-", "--json"], mol.as_bytes()), biot);
    let crlf = mol.replace('\n', "\r\n");
    assert_eq!(
        reply(&["mol", "biot", "-", "--json"], crlf.as_bytes()),
        biot
    );
    let named = format!("Example{mol}");
    let explicit = reply(&["mol", "biot", "-", "--json"], named.as_bytes());
    assert_eq!(explicit["id"], "Example");
    assert_eq!(explicit["smiles"], biot["smiles"]);

    let call = json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{
        "name":"mol_biot","arguments":{"args":["demo.mol"],"flags":{"json":true}}
    }});
    let rpc = reply(
        &["mcp", "--root", dir.path().to_str().unwrap()],
        format!("{call}\n").as_bytes(),
    );
    let result = &rpc["result"];
    assert_eq!(result["isError"], false, "{rpc}");
    let text = result["content"][0]["text"].as_str().unwrap();
    assert_eq!(serde_json::from_str::<Value>(text).unwrap(), biot);
}
