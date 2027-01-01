//! Through the real binary: the file a call names with `out`, and the format it asks for, are those of the same command without
//! `--json` (#10359). Both run in the same folder with the same relative names.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_mzlab-cli");
const REPO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

/// A folder holding the inputs of the commands below. Every number is invented.
fn folder(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("mzlab_mcp_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    for (from, to) in [
        ("crates/mzlab-feat/tests/data/pair/pos.mzfeat", "pos.mzfeat"),
        ("crates/mzlab-feat/tests/data/pair/neg.mzfeat", "neg.mzfeat"),
        (
            "crates/mzlab-feat/tests/data/tablediff/a.mzfeat",
            "a.mzfeat",
        ),
        (
            "crates/mzlab-feat/tests/data/tablediff/b.mzfeat",
            "b.mzfeat",
        ),
        ("tests/golden/ref/msntree_rotta/msn.mzML", "msn.mzML"),
        ("tests/data/untargeted/mzmine/tabella_pos.csv", "lipids.csv"),
        ("tests/dati/fukui_sites_input.json", "sites.json"),
        ("tests/dati/fukui_sites_reatt.json", "reatt.json"),
    ] {
        std::fs::copy(Path::new(REPO).join(from), root.join(to)).unwrap();
    }
    for (name, text) in [
        ("a.csv", "id,mz,rt\n1,100,1\n2,200,2\n"),
        ("b.csv", "id,mz,rt\n1,100.1,1.02\n"),
        ("targets.csv", "id,mz,rt,rt_min,rt_max\n1,100,1,0,2\n"),
        (
            "ions.csv",
            "id,mz,rt_min,rt_max,compound,role\n1,100,0,2,x,quantifier\n2,101,0,2,x,qualifier\n",
        ),
        ("standards.csv", "id,conc\n1,10\n2,20\n"),
        ("lipid_standards.csv", "id,class,conc,unit\n1,PC,10,nM\n"),
        ("areas.csv", "file,id,area,state\nmsn.mzML,1,10,detected\n"),
        (
            "samples.json",
            r#"{"schema":"samples/1","columns":[],"samples":[{"file":"msn.mzML","sha256":"","sub_sample":"","kind":"sample","blank_kind":null,"time":null,"time_unit":"min","time_min":null,"time_confirmed":false,"series":"","replicate":1,"concentration":null,"concentration_unit":null,"injection_order":1,"istd":false,"note":"","compound":"","sample_id":"","polarity":null,"matrix":"","batch":"","acquired":null,"group":"","reinjection":false,"extra":{}}]}"#,
        ),
    ] {
        std::fs::write(root.join(name), text).unwrap();
    }
    root
}

fn shell(root: &Path, words: &[&str]) -> Output {
    Command::new(BIN)
        .args(words)
        .current_dir(root)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

/// `words` of a command line as a tool call: the words before the first operand or flag name the tool.
fn request(words: &[&str]) -> String {
    let n = if words[0] == "estimate" { 1 } else { 2 };
    let (mut args, mut flags) = (Vec::new(), Vec::new());
    let mut rest = words[n..].iter().peekable();
    while let Some(w) = rest.next() {
        let Some(flag) = w.strip_prefix("--") else {
            args.push(format!("\"{w}\""));
            continue;
        };
        let value = rest
            .next_if(|v| !v.starts_with("--"))
            .map_or("true".into(), |v| format!("\"{v}\""));
        flags.push(format!("\"{flag}\":{value}"));
    }
    format!(
        r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"{}","arguments":{{"args":[{}],"flags":{{{}}}}}}}}}"#,
        words[..n].join("_"),
        args.join(","),
        flags.join(",")
    )
}

/// The answer of a server in `root` to one call.
fn tool(root: &Path, words: &[&str]) -> String {
    let mut c = Command::new(BIN)
        .args(["mcp", "--root", ".", "--share", "tables"])
        .current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    writeln!(c.stdin.take().unwrap(), "{}", request(words)).unwrap();
    String::from_utf8(c.wait_with_output().unwrap().stdout).unwrap()
}

fn words(line: &str) -> Vec<&str> {
    line.split(' ').collect()
}

#[test]
fn a_file_named_with_out_has_the_bytes_of_the_command_without_json() {
    let root = folder("out");
    for line in [
        "estimate msn.mzML",
        "mol biot smiles:CCO",
        "mol draw smiles:CCO",
        "mol draw smiles:CCO --format svg",
        "mol draw smiles:CCO --format png",
        "mol draw smiles:CCO --format ket",
        "mol draw smiles:CCO --format cdxml",
        "mol draw smiles:CCO --format molfile",
        "mol parent smiles:CCO",
        "mol parent-ms2 msn.mzML --scan 1",
        "mol sites sites.json --reactivity reatt.json",
        "quant carryover areas.csv --samples samples.json",
        "quant ion-ratio msn.mzML --targets ions.csv --standards msn.mzML",
        "quant lipids lipids.csv --polarity positive --standards lipid_standards.csv",
        "quant semi a.mzfeat --standards standards.csv",
        "quant targets msn.mzML --targets targets.csv",
        "quant targets msn.mzML --targets targets.csv --format csv",
        "quant union a.csv b.csv",
        "table compare a.mzfeat --ref s1 --format csv",
        "table diff a.mzfeat b.mzfeat --format csv",
        "table pair pos.mzfeat neg.mzfeat",
    ] {
        let mut call = words(line);
        call.extend(["--out", "out.bin"]);
        let plain = shell(&root, &call);
        let file = root.join("out.bin");
        let want = std::fs::read(&file)
            .unwrap_or_else(|_| panic!("{line}: {}", String::from_utf8_lossy(&plain.stderr)));
        std::fs::remove_file(&file).unwrap();
        let answer = tool(&root, &call);
        let got = std::fs::read(&file).unwrap_or_else(|_| panic!("{line}: {answer}"));
        std::fs::remove_file(&file).unwrap();
        assert!(
            got == want,
            "{line}\nMCP: {}\nshell: {}",
            String::from_utf8_lossy(&got[..got.len().min(200)]),
            String::from_utf8_lossy(&want[..want.len().min(200)])
        );
    }
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn json_stays_the_answer_without_a_file_and_in_a_json_file() {
    let root = folder("json");
    let ok = r#""isError":false"#;
    let a = tool(&root, &words("quant union a.csv b.csv"));
    assert!(a.contains(ok) && a.contains("union/1"), "{a}");
    for line in [
        "quant union a.csv b.csv --out u.JSON",
        "quant union a.csv b.csv --json --out v.csv",
    ] {
        tool(&root, &words(line));
    }
    for name in ["u.JSON", "v.csv"] {
        let text = std::fs::read_to_string(root.join(name)).unwrap();
        assert!(text.starts_with(r#"{"schema":"union/1""#), "{name}: {text}");
    }
    // a format without a file is the text itself, not refused and not the JSON
    let a = tool(&root, &words("table diff a.mzfeat b.mzfeat --format csv"));
    assert!(a.contains(ok) && a.contains(r#""text":"class,"#), "{a}");
    // a failure is still one error/1 when the server adds no --json
    let a = tool(&root, &words("quant union missing.csv --out w.csv"));
    assert!(
        a.contains(r#""isError":true"#) && a.contains("error/1"),
        "{a}"
    );
    assert!(!root.join("w.csv").exists());
    std::fs::remove_dir_all(&root).ok();
}
