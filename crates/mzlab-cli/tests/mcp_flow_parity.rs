//! Flow through `mzlab-cli mcp` is Flow at the command line: the same files with the same options, once by tool calls and once by commands in the same
//! folder, leave the same bytes (batch, saved and opened run, report, record, reviewed plan) and give the same answers. Only run times are masked.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{json, Value};

const CLI: &str = env!("CARGO_BIN_EXE_mzlab-cli");

/// One answer: the exit code, the document and what was said beside it.
struct Said {
    exit: i64,
    text: String,
    beside: String,
}

/// The answers of a server on `root` to the calls `(tool, arguments)`.
fn by_mcp(root: &Path, calls: &[(&str, Value)]) -> Vec<Said> {
    let mut server = Command::new(CLI)
        .args(["mcp", "--share", "tables", "--root"])
        .arg(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut requests = server.stdin.take().unwrap();
    for (tool, args) in calls {
        let call = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": tool, "arguments": args}});
        writeln!(requests, "{call}").unwrap();
    }
    drop(requests);
    let out = server.wait_with_output().unwrap();
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|l| {
            let r = serde_json::from_str::<Value>(l).unwrap()["result"].clone();
            let block = |i: usize| r["content"][i]["text"].as_str().unwrap_or("").to_string();
            Said {
                exit: r["_meta"]["mzlab"]["exit_code"].as_i64().unwrap(),
                text: block(0),
                beside: block(1),
            }
        })
        .collect()
}

/// The command a tool call stands for, run in `root`: the words of the tool's name, `args`, then the flags.
fn by_command(root: &Path, tool: &str, args: &Value) -> Said {
    let mut line: Vec<String> = tool.splitn(2, '_').map(String::from).collect();
    let word = |v: &Value| v.as_str().map_or(v.to_string(), String::from);
    line.extend(args["args"].as_array().into_iter().flatten().map(word));
    for (name, v) in args["flags"].as_object().into_iter().flatten() {
        for one in v.as_array().unwrap_or(&vec![v.clone()]) {
            line.push(format!("--{name}"));
            line.extend((*one != json!(true)).then(|| word(one)));
        }
    }
    let o = Command::new(CLI)
        .args(&line)
        .current_dir(root)
        .output()
        .unwrap();
    Said {
        exit: o.status.code().unwrap().into(),
        text: String::from_utf8(o.stdout).unwrap(),
        beside: String::from_utf8(o.stderr).unwrap(),
    }
}

/// `v` without what a clock decides: run times, the record's own hash and the size and hash of the files that hold run times.
fn untimed(v: &mut Value) {
    match v {
        Value::Object(o) => {
            let holds_times = ["prov.json", "report.json"]
                .iter()
                .any(|n| o.get("path").and_then(Value::as_str) == Some(n));
            o.retain(|k, _| {
                !["ms", "total_ms", "self_sha256"].contains(&k.as_str())
                    && !(holds_times && ["bytes", "sha256"].contains(&k.as_str()))
            });
            o.values_mut().for_each(untimed);
        }
        Value::Array(a) => a.iter_mut().for_each(untimed),
        _ => {}
    }
}

fn plain(text: &str) -> String {
    serde_json::from_str::<Value>(text).map_or(text.to_string(), |mut v| {
        untimed(&mut v);
        v.to_string()
    })
}

/// Every file under `dir` by its path; a JSON file without its run times. A package is compared once opened, the server's log is its own.
fn files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(top: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            let name = p.strip_prefix(top).unwrap().to_string_lossy().into_owned();
            if p.is_dir() {
                walk(top, &p, out);
            } else if !name.ends_with(".flowpkg") && name != "mcp-log.jsonl" {
                let b = std::fs::read(&p).unwrap();
                let b = match name.ends_with(".json") {
                    true => plain(&String::from_utf8(b).unwrap()).into_bytes(),
                    false => b,
                };
                out.insert(name, b);
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

fn assert_same_files(mcp: &BTreeMap<String, Vec<u8>>, cli: &BTreeMap<String, Vec<u8>>) {
    assert_eq!(
        mcp.keys().collect::<Vec<_>>(),
        cli.keys().collect::<Vec<_>>()
    );
    for (name, b) in mcp {
        assert!(*b == cli[name], "{name} differs");
    }
}

/// `ROOT/data` with the files of a case, made again for each side so that both work at the same path.
fn root_with(base: &Path, inputs: &[(String, Vec<u8>)]) -> PathBuf {
    let root = base.join("root");
    std::fs::remove_dir_all(&root).ok();
    std::fs::create_dir_all(root.join("data")).unwrap();
    for (name, b) in inputs {
        std::fs::write(root.join("data").join(name), b).unwrap();
    }
    root
}

/// The calls of a case on both sides: same exit codes, same answers, same files. Gives the answers of the server and of the commands.
fn both(tag: &str, inputs: &[(String, Vec<u8>)], calls: &[(&str, Value)]) -> [Vec<Said>; 2] {
    let base = tempfile::Builder::new().prefix(tag).tempdir().unwrap();
    let root = root_with(base.path(), inputs);
    let mcp = by_mcp(&root, calls);
    let left = files(&root);
    let root = root_with(base.path(), inputs);
    let cli: Vec<Said> = calls.iter().map(|(t, a)| by_command(&root, t, a)).collect();
    assert_eq!(mcp.len(), cli.len());
    for ((m, c), (tool, _)) in mcp.iter().zip(&cli).zip(calls) {
        assert_eq!(m.exit, c.exit, "{tag} {tool}: {} / {}", m.text, c.beside);
        if !c.text.is_empty() {
            assert_eq!(plain(&m.text), plain(&c.text), "{tag} {tool}");
        }
    }
    assert_same_files(&left, &files(&root));
    [mcp, cli]
}

fn example(name: &str) -> (String, Vec<u8>) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mzlab/web/esempi");
    (name.to_string(), std::fs::read(dir.join(name)).unwrap())
}

/// A run of the Flow button, then all that a finished run is asked for.
fn chain(names: &[&str], options: Value) -> Vec<(&'static str, Value)> {
    let data: Vec<String> = names.iter().map(|n| format!("data/{n}")).collect();
    let mut flags = json!({"out": "out", "workers": 1, "json": true});
    let own = options.as_object().unwrap().clone();
    flags.as_object_mut().unwrap().extend(own);
    let run = "out/g1/run";
    vec![
        ("flow_batch", json!({"args": data, "flags": flags})),
        (
            "flow_tables",
            json!({"args": [run], "flags": {"json": true}}),
        ),
        ("flow_report", json!({"args": [run]})),
        (
            "flow_record",
            json!({"args": [run], "flags": {"roles": "out/g1/samples.json", "out": "run.json"}}),
        ),
        (
            "flow_save",
            json!({"args": [run], "flags": {"out": "a.flowpkg", "json": true}}),
        ),
        (
            "flow_open",
            json!({"args": ["a.flowpkg"], "flags": {"out": "again", "in": ["data"], "json": true}}),
        ),
    ]
}

/// A chain that must end well: exit 0 everywhere and a table with rows.
fn whole(tag: &str, inputs: &[(String, Vec<u8>)], options: Value) {
    let names: Vec<&str> = inputs.iter().map(|(n, _)| n.as_str()).collect();
    let mut calls = chain(&names, options);
    // the same batch again takes every file from the cache; one case is enough, a debug build is slow
    if tag == "mrm" {
        calls.insert(1, calls[0].clone());
    }
    let [mcp, _] = both(tag, inputs, &calls);
    assert!(
        mcp.iter().all(|m| m.exit == 0),
        "{tag}: {:?}",
        mcp.iter().map(|m| &m.text).collect::<Vec<_>>()
    );
    let batch: Value = serde_json::from_str(&mcp[0].text).unwrap();
    assert_eq!(batch["groups"][0]["state"], "complete", "{batch}");
}

#[test]
fn mrm_files() {
    let two = ["MRM-Sample-0min.mzML", "MRM-Sample-15min.mzML"].map(example);
    whole("mrm", &two, json!({}));
}

#[test]
fn a_full_scan_file_with_a_value_of_the_user() {
    let one = [example("FullScan-30min.mzML")];
    whole(
        "full",
        &one,
        json!({"preset": "q1", "set": ["det.min_height=20000"]}),
    );
}

#[test]
fn dda_files() {
    let two = ["HRMS-0min.mzML", "HRMS-10min.mzML"].map(example);
    whole("dda", &two, json!({}));
}

/// The DIA look-alike of the synthetic data, with the analyzer of a high-resolution instrument. `None` without python3 and numpy, never in CI.
fn dia() -> Option<(String, Vec<u8>)> {
    let tools = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools");
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("dia.mzML");
    let code = "import sys; sys.path.insert(0, sys.argv[1]); from pathlib import Path; import numpy as np; \
                from synthetic_data_series import dia; dia(Path(sys.argv[2]), np.random.default_rng(5))";
    let made = Command::new("python3")
        .args(["-c", code])
        .args([&tools, &file])
        .output()
        .is_ok_and(|o| o.status.success());
    if !made {
        assert!(
            ["MZLAB_GOLDEN_STRICT", "CI", "GITHUB_ACTIONS"]
                .iter()
                .all(|k| std::env::var_os(k).is_none()),
            "python3 or numpy missing"
        );
        eprintln!("skipped: python3/numpy not available");
        return None;
    }
    let low = r#"<cvParam cvRef="MS" accession="MS:1000651" name="3200 QTRAP" value=""/>"#;
    let high = r#"<componentList count="1"><analyzer order="1"><cvParam cvRef="MS" accession="MS:1000484" name="orbitrap" value=""/></analyzer></componentList>"#;
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains(low));
    Some(("dia.mzML".into(), text.replace(low, high).into_bytes()))
}

#[test]
fn a_dia_file() {
    if let Some(one) = dia() {
        whole("dia", &[one], json!({"preset": "dia"}));
    }
}

#[test]
fn a_reviewed_plan_is_flow_run() {
    let base = tempfile::tempdir().unwrap();
    let one = [example("HRMS-0min.mzML")];
    let root = root_with(base.path(), &one);
    let auto = json!({"args": ["data/HRMS-0min.mzML"], "flags": {"out": "auto"}});
    assert_eq!(by_command(&root, "flow_auto", &auto).exit, 0);
    let plan = std::fs::read(root.join("auto/g1/mzflow.json")).unwrap();
    let plan: Value = serde_json::from_slice(&plan).unwrap();
    let inputs = ["data", "auto/g1/samples.json"];
    let set = "det.min_height=50000";
    let seen = by_mcp(
        &root,
        &[
            ("plan_propose", json!({"name": "p", "plan": plan})),
            (
                "plan_review",
                json!({"name": "p", "inputs": inputs, "sets": [set]}),
            ),
        ],
    );
    assert!(seen.iter().all(|s| s.exit == 0), "{}", seen[1].text);
    let id = serde_json::from_str::<Value>(&seen[1].text).unwrap()["review_id"].clone();
    // another process: what was reviewed outlives the server
    let ran = by_mcp(&root, &[("plan_execute", json!({"review_id": id}))]);
    let left = files(&root.join("runs/p"));
    std::fs::remove_dir_all(root.join("runs")).unwrap();
    // the answer names the folder of the run, whole as the server gives it
    let out = root.canonicalize().unwrap().join("runs/p");
    let flags = json!({"in": inputs, "set": set, "out": out, "json": true});
    let cli = by_command(
        &root,
        "flow_run",
        &json!({"args": ["plans/p.json"], "flags": flags}),
    );
    assert_eq!((ran[0].exit, cli.exit), (0, 0), "{}", cli.beside);
    assert_eq!(plain(&ran[0].text), plain(&cli.text));
    assert!(left.contains_key("prov.json"));
    assert_same_files(&left, &files(&root.join("runs/p")));
}

/// What stops a run or takes a file out of it: the same exit code, the same `error/1`, the same files left behind.
#[test]
fn what_goes_wrong_is_told_in_the_same_way() {
    let bad = [
        example("MRM-Sample-0min.mzML"),
        ("bad.mzML".into(), b"not a spectrum file".to_vec()),
    ];
    let good = "data/MRM-Sample-0min.mzML";
    let call = |files: &[&str], more: Value| {
        let mut flags = json!({"out": "out", "json": true});
        let own = more.as_object().unwrap().clone();
        flags.as_object_mut().unwrap().extend(own);
        ("flow_batch", json!({"args": files, "flags": flags}))
    };
    let calls = [
        call(&[good, "data/bad.mzML"], json!({"out": "part"})),
        call(&["data/absent.mzML"], json!({})),
        call(&[], json!({})),
        call(&[good], json!({"preset": "none"})),
        call(&[good], json!({"colour": "red"})),
        call(&[good], json!({"set": ["mrm.absent=1"]})),
        call(&[good], json!({"lib": ["data/absent.msp"]})),
        call(&[good], json!({"tp": "not a molecule"})),
        (
            "flow_open",
            json!({"args": ["data/bad.mzML"], "flags": {"json": true}}),
        ),
    ];
    // the server names a file from the root it was given: these answers are compared by code and key
    let base = tempfile::tempdir().unwrap();
    let root = root_with(base.path(), &bad);
    let mcp = by_mcp(&root, &calls);
    let left = files(&root);
    let root = root_with(base.path(), &bad);
    for (m, (tool, args)) in mcp.iter().zip(&calls) {
        let c = by_command(&root, tool, args);
        assert!(
            m.exit != 0 && m.exit == c.exit,
            "{args}: {} {}",
            m.exit,
            c.exit
        );
        let key = |t: &str| serde_json::from_str::<Value>(t).unwrap()["error_key"].clone();
        let told = Some(c.text.as_str()).filter(|t| !t.is_empty());
        let told = told.unwrap_or_else(|| c.beside.lines().last().unwrap());
        assert_eq!(key(&m.text), key(told), "{args}");
    }
    assert_same_files(&left, &files(&root));
}

/// A file cut in half is read in part and the run goes on: the line that says so at the terminal reaches the client too.
#[test]
fn a_file_read_in_part_is_said_to_the_client() {
    let (name, whole) = example("HRMS-0min.mzML");
    let cut = ("cut.mzML".to_string(), whole[..whole.len() / 2].to_vec());
    let args = json!({"args": ["data/HRMS-0min.mzML", "data/cut.mzML"], "flags": {"out": "out", "workers": 1, "json": true}});
    let [mcp, cli] = both("cut", &[(name, whole), cut], &[("flow_batch", args)]);
    let line = |s: &Said| {
        let mut l = s
            .beside
            .lines()
            .filter(|l| l.starts_with("warn.file.truncated: cut.mzML: "));
        l.next().map(String::from)
    };
    assert!(line(&cli[0]).is_some(), "{}", cli[0].beside);
    assert_eq!(line(&mcp[0]), line(&cli[0]), "{}", mcp[0].beside);
    assert!(!mcp[0].beside.contains("done in"), "{}", mcp[0].beside);
}

/// Two studies in a queue, one of them a `flow sweep`: the same files by a tool call and by the command; a job cannot name a file outside the root.
#[test]
fn a_queue_of_studies() {
    let two = ["MRM-Sample-0min.mzML", "MRM-Sample-15min.mzML"].map(example);
    let job = |name: &str, more: &[&str]| {
        let mut args = vec!["data/MRM-Sample-0min.mzML", "data/MRM-Sample-15min.mzML"];
        args.extend(more);
        json!({"name": name, "args": args}).to_string()
    };
    let jobs = [job("plain", &[]), job("two", &["--vary", "mrm.snr=10,30"])];
    let queue = json!({"flags": {"job": jobs, "out": "q", "workers": 1, "json": true}});
    let [mcp, _] = both("queue", &two, &[("flow_queue", queue)]);
    assert_eq!(mcp[0].exit, 0, "{} {}", mcp[0].text, mcp[0].beside);
    let doc: Value = serde_json::from_str(&mcp[0].text).unwrap();
    assert_eq!(doc["jobs"][1]["result"], "two/sweep.json", "{doc}");

    let base = tempfile::tempdir().unwrap();
    let root = root_with(base.path(), &two);
    std::fs::write(base.path().join("outside.mzML"), &two[0].1).unwrap();
    let away = base.path().join("outside.mzML").display().to_string();
    let job = json!({"name": "out", "args": [away]}).to_string();
    let call = ("flow_queue", json!({"flags": {"job": [job], "out": "q"}}));
    let said = by_mcp(&root, &[call]);
    assert!(
        said[0].exit != 0 && said[0].text.contains("err.mcp.path.outside"),
        "{}",
        said[0].text
    );
    assert!(!root.join("q").exists());
}
