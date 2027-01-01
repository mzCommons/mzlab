//! CLI-HELP-COMPLETE: every command answers `--help` with its usage, its flags and its exit codes, and no flag of a help is missing from the
//! catalog the manual and the MCP tools are made from. The help is read here without the catalog's reader of it.

use std::collections::BTreeSet;

use super::names_exits;
use crate::cmd::entries;

/// Flags every command takes, listed once in the catalog.
const GLOBAL: &[&str] = &[
    "--json",
    "--cache",
    "--max-runtime",
    "--function",
    "--lock-mass",
    "--help",
];

fn run(words: &[&str]) -> crate::Outcome {
    crate::execute(&words.iter().map(|w| w.to_string()).collect::<Vec<_>>())
}

fn help(name: &str) -> String {
    let mut words: Vec<&str> = name.split(' ').collect();
    words.push("--help");
    let o = run(&words);
    assert_eq!((o.code, o.stderr.as_str()), (0, ""), "{name} --help");
    String::from_utf8(o.stdout).unwrap()
}

fn listed(name: &str) -> BTreeSet<String> {
    let mut words = vec!["commands", "--json"];
    words.extend(name.split(' '));
    let doc: serde_json::Value = serde_json::from_slice(&run(&words).stdout).unwrap();
    let c = doc["commands"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["path"] == name)
        .unwrap();
    let flags = c["flags"].as_array().into_iter().flatten();
    flags
        .map(|f| f["name"].as_str().unwrap().to_string())
        .collect()
}

/// The `--flag` words of `text`.
fn flags(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
        .filter(|w| w.starts_with("--") && w.len() > 2)
}

/// The flags a help gives `name` itself: those of its usage forms and of the lines that start with a flag.
fn own_flags(text: &str, name: &str) -> BTreeSet<String> {
    let (mut out, mut form) = (BTreeSet::new(), false);
    for line in text.lines() {
        let t = line.trim_start();
        let usage = t.strip_prefix("usage:").map_or(t, str::trim_start);
        let indent = line.len() - t.len();
        if let Some(rest) = usage.strip_prefix("mzlab-cli ") {
            form = rest == name || rest.starts_with(&format!("{name} "));
        } else if !t.starts_with(['[', '(']) {
            form = false;
        }
        let before = usage.split("   ").next().unwrap_or(usage);
        if form {
            out.extend(flags(before).map(String::from));
        } else if (1..=8).contains(&indent) && t.starts_with("--") {
            let first = t.split([' ', ',']).next().unwrap_or(t);
            out.extend(flags(first).map(String::from));
        }
    }
    out
}

#[test]
fn every_help_states_usage_flags_and_exit_codes() {
    let mut wrong = Vec::new();
    for e in entries() {
        let text = help(e.name);
        if !text.contains(&format!("mzlab-cli {}", e.name)) {
            wrong.push(format!("{}: no usage", e.name));
        }
        if !names_exits(&text) {
            wrong.push(format!("{}: no exit codes", e.name));
        }
        let written: BTreeSet<&str> = flags(&text).collect();
        for f in listed(e.name) {
            if !written.contains(f.as_str()) && !GLOBAL.contains(&f.as_str()) {
                wrong.push(format!("{}: {f} is not in the help", e.name));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn every_flag_of_a_help_is_in_the_catalog() {
    let mut wrong = Vec::new();
    for e in entries() {
        let listed = listed(e.name);
        for f in own_flags(&help(e.name), e.name) {
            if !listed.contains(&f) && !GLOBAL.contains(&f.as_str()) {
                wrong.push(format!("{}: {f} is not in the catalog", e.name));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A flag the catalog names must be one the command reads: a file that is not there stops the run before anything is done.
#[test]
fn the_parser_knows_the_flags_of_the_catalog() {
    let mut wrong = Vec::new();
    // `serve` starts a server
    for e in entries().filter(|e| e.name != "serve") {
        let table = crate::catalog::usage_of(e).flags;
        for f in listed(e.name) {
            if table.iter().any(|t| t.name == f) {
                continue;
            }
            let mut words: Vec<&str> = e.name.split(' ').collect();
            // the value names a folder that is not there, so that nothing can be written
            words.extend([
                "cli_help_no_such_file.mzML",
                f.as_str(),
                "cli_help_no_such_dir/x",
            ]);
            // `--old-lib`, `--in` and `--search` are read only beside `--lib`
            if e.name == "flow report" && ["--old-lib", "--in", "--search"].contains(&f.as_str()) {
                words.extend(["--lib", "cli_help_no_such_file.msp"]);
            }
            let o = run(&words);
            if o.stderr.contains(&format!("unknown option {f}"))
                || o.stderr.contains(&format!("unknown argument {f}"))
            {
                wrong.push(format!("{} refuses {f}", e.name));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_built_help_and_an_added_exit_line() {
    let t = help("flow command");
    assert!(
        t.contains("usage: mzlab-cli flow command PLAN.json") && t.contains("output: "),
        "{t}"
    );
    assert!(t.contains("exit codes: 0 ok, ") && t.contains("DOI"), "{t}");
    // a text that says its exit codes is not given a second list
    let t = help("dad trace");
    assert_eq!(t.to_lowercase().matches("exit codes:").count(), 1, "{t}");
    let t = help("msn graph");
    assert!(
        t.contains("exit codes: 0 ok, ") && t.contains("DOI").eq(&false),
        "{t}"
    );
    assert!(!names_exits("an id the file does not have: exit 5"));
}
