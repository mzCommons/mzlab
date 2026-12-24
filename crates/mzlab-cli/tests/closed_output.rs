//! The real binary with an output nobody reads: stderr or stdout closed by its reader (`2>&1 | head`), or on a full disk. The answer and the exit code
//! stay; a lost standard output on a full disk is exit 2; nothing aborts.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_mzlab-cli");
const PLAN: &str = r#"{"format":"mzflow/2","inputs":[{"name":"a.mzML","type":"raw"}],"steps":[
{"id":"idx","step":"index.mzidx@1","in":{"source":["file:a.mzML"]}},{"id":"det","step":"features.detect@1","in":{"index":["idx.index"]}}]}"#;

/// The writing end of a pipe whose reader is gone.
fn closed() -> Stdio {
    std::io::pipe().unwrap().1.into()
}

/// A disk that is always full; only Linux has one.
#[cfg(target_os = "linux")]
fn full() -> Stdio {
    let f = std::fs::File::options().write(true).open("/dev/full");
    f.unwrap().into()
}

fn run(args: &[&str], input: &str, out: Stdio, err: Stdio) -> Output {
    let mut c = Command::new(BIN)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(out)
        .stderr(err)
        .spawn()
        .unwrap();
    // a command that does not read it may be gone already
    let _ = c.stdin.take().unwrap().write_all(input.as_bytes());
    c.wait_with_output().unwrap()
}

fn folder(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mzlab_closed_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Each command of the catalog without arguments: most of them answer with a usage error, text on stderr and `error/1` on stdout.
#[test]
fn every_command_answers_when_nobody_reads_stderr() {
    let o = run(&["commands", "--json"], "", Stdio::piped(), closed());
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    let mut seen = 0;
    for c in v["commands"].as_array().unwrap() {
        let words = c["synopsis"].as_str().unwrap().split(' ');
        let name: Vec<&str> = words
            .take_while(|w| w.starts_with(|c: char| c.is_ascii_lowercase()))
            .chain(["--json"])
            .collect();
        if name[0] == "serve" {
            continue; // it would go on serving
        }
        let read = run(&name, "", Stdio::piped(), Stdio::piped());
        let gone = run(&name, "", Stdio::piped(), closed());
        assert_eq!(gone.status.code(), read.status.code(), "{name:?}");
        assert_eq!(gone.stdout, read.stdout, "{name:?}");
        seen += 1;
    }
    assert!(seen > 100, "{seen} commands");
}

fn flow(dir: &Path, tag: &str, events: bool, out: Stdio, err: Stdio) -> (Option<i32>, Output) {
    let at = |n: &str| dir.join(n).to_str().unwrap().to_string();
    let (plan, data, to) = (at("plan.json"), at("a.mzML"), at(tag));
    let mut a = vec!["flow", "run", &plan, "--in", &data, "--out", &to];
    a.extend(events.then_some("--events"));
    let o = run(&a, "", out, err);
    (o.status.code(), o)
}

/// A run says one line per job on stderr and, with `--events`, on stdout: a reader that goes away does not stop it.
#[test]
fn a_run_ends_when_nobody_reads_its_progress() {
    let dir = folder("flow");
    let script = "import sys, numpy as np; sys.path.insert(0, sys.argv[1]); from pathlib import Path; \
                  import dati_sintetici as d; d.full_scan(Path(sys.argv[2]), 0.0, np.random.default_rng(1))";
    let made = Command::new("python3")
        .args(["-c", script])
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools"))
        .arg(dir.join("a.mzML"))
        .status();
    if !made.is_ok_and(|s| s.success()) {
        assert!(std::env::var("MZLAB_GOLDEN_STRICT").is_err(), "no numpy");
        eprintln!("skipped: python3/numpy not available");
        return;
    }
    std::fs::write(dir.join("plan.json"), PLAN).unwrap();
    let peaks = |tag: &str| std::fs::read(dir.join(tag).join("det-a.mzfeatf")).unwrap();
    let (code, o) = flow(&dir, "read", true, Stdio::piped(), Stdio::piped());
    let said = String::from_utf8_lossy(&o.stderr).into_owned();
    assert_eq!(code, Some(0), "{said}");
    assert!(!o.stdout.is_empty() && !said.is_empty());
    let (code, _) = flow(&dir, "gone", true, closed(), closed());
    assert_eq!(code, Some(0));
    assert_eq!(peaks("gone"), peaks("read"));
    #[cfg(target_os = "linux")]
    {
        // the events are lost, the folder is whole: exit 6 as for every standard output on a full disk
        let (code, o) = flow(&dir, "full", true, full(), Stdio::piped());
        let said = String::from_utf8_lossy(&o.stderr).into_owned();
        assert_eq!(code, Some(6), "{said}");
        assert!(said.contains("the standard output could not be written"));
        assert_eq!(peaks("full"), peaks("read"));
        assert!(dir.join("full/prov.json").is_file());
        let (code, _) = flow(&dir, "full2", false, Stdio::piped(), full());
        assert_eq!(code, Some(0));
        assert_eq!(peaks("full2"), peaks("read"));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Two calls that end with a message on stderr: the server lives on for the second one when the client does not read stderr.
#[test]
fn the_mcp_server_outlives_its_stderr() {
    let dir = folder("mcp");
    let call = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"file_info","arguments":{"args":["no.mzML"]}}}"#;
    let input = format!("{call}\n{call}\n");
    let args = ["mcp", "--root", dir.to_str().unwrap()];
    let read = run(&args, &input, Stdio::piped(), Stdio::piped());
    let gone = run(&args, &input, Stdio::piped(), closed());
    assert_eq!((gone.status.code(), &gone.stdout), (Some(0), &read.stdout));
    assert_eq!(gone.stdout.iter().filter(|b| **b == b'\n').count(), 2);
    // a client that went away is the normal end
    let left = run(&args, &input, closed(), closed());
    assert_eq!(left.status.code(), Some(0));
    #[cfg(target_os = "linux")]
    assert_eq!(run(&args, &input, full(), closed()).status.code(), Some(6));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The first line of `serve` is its address: a server whose address was lost would run unknown.
#[cfg(target_os = "linux")]
#[test]
fn serve_ends_when_its_address_cannot_be_written() {
    let dir = folder("serve");
    std::fs::write(dir.join("index.html"), "x").unwrap();
    let args = ["serve", dir.to_str().unwrap()];
    let o = run(&args, "", full(), Stdio::piped());
    let said = String::from_utf8_lossy(&o.stderr).into_owned();
    assert_eq!(o.status.code(), Some(6), "{said}");
    assert!(
        said.contains("the standard output could not be written"),
        "{said}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// `println!` panics on a closed pipe: an answer goes through `Outcome::stdout`.
#[test]
fn no_source_prints_with_the_macro_that_panics() {
    let mut left = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
    let mut found = Vec::new();
    while let Some(p) = left.pop() {
        if p.is_dir() {
            left.extend(std::fs::read_dir(&p).unwrap().map(|e| e.unwrap().path()));
        } else if !p.to_string_lossy().contains("test") {
            let text = std::fs::read_to_string(&p).unwrap_or_default();
            let hit = |l: &&str| {
                l.trim_start().starts_with("print!(") || l.trim_start().starts_with("println!(")
            };
            found.extend(
                text.lines()
                    .filter(hit)
                    .map(|l| format!("{}: {l}", p.display())),
            );
        }
    }
    assert!(found.is_empty(), "{found:#?}");
}
