//! The two string forms of the whole `commands --json` listing (`commands/2`): `exit_codes` as one string of digits (`exit_codes_note`) and `stdout`
//! as one string of words (`stdout_note`). `stdout_of` and `exits_of` put the full forms back, and the result is the `stdout` and `exit_codes` of
//! `commands --json PATH`.

use crate::cmd::entries;
use crate::execute;
use serde_json::{json, Value};

/// The `stdout` object of a command of the whole listing, from its words: `--json` is `json_flag`, a word with a `/` the schema (only `/N` when
/// its name is the path with `-`), another one the
/// format; with no format it is text when there is a `--json`, else json. A missing one is json with no schema.
pub(crate) fn stdout_of(c: &Value) -> Value {
    let words = c.get("stdout").map_or("", |s| s.as_str().expect("words"));
    let mut o = json!({});
    for w in words.split_whitespace() {
        match w {
            "--json" => o["json_flag"] = json!(true),
            w if w.starts_with('/') => {
                let path = crate::catalog_restore_tests::path_of(c);
                o["schema"] = json!(path.replace(' ', "-") + w);
            }
            w if w.contains('/') => o["schema"] = json!(w),
            w => o["format"] = json!(w),
        }
    }
    if o.get("format").is_none() {
        let text = o.get("json_flag").is_some();
        o["format"] = json!(if text { "text" } else { "json" });
    }
    o
}

/// The `exit_codes` array of a command of the whole listing (`None` when it leaves them to the derived rule): one code per digit.
pub(crate) fn exits_of(c: &Value) -> Option<Value> {
    let s = c.get("exit_codes")?.as_str().expect("a string of digits");
    let codes: Vec<u32> = s.chars().map(|d| d.to_digit(10).unwrap()).collect();
    Some(json!(codes))
}

fn run(args: &[&str]) -> Value {
    let o = execute(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    assert_eq!(o.code, 0, "{args:?}: {}", o.stderr);
    serde_json::from_slice(&o.stdout).unwrap()
}

/// Nothing is lost, only written shorter: the strings put back are the full listing's members.
#[test]
fn the_strings_of_the_whole_listing_put_back_are_the_full_members() {
    let doc = run(&["commands", "--json"]);
    let (mut strings, mut codes) = (0, 0);
    for (e, c) in entries().zip(doc["commands"].as_array().unwrap()) {
        let mut path = vec!["commands", "--json"];
        path.extend(e.name.split(' '));
        let full = run(&path);
        let whole = full["commands"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["path"] == e.name)
            .unwrap();
        assert_eq!(stdout_of(c), whole["stdout"], "{}", e.name);
        strings += usize::from(c.get("stdout").is_some());
        if let Some(v) = exits_of(c) {
            codes += 1;
            assert_eq!(v, whole["exit_codes"], "{}", e.name);
        }
        assert!(whole["exit_codes"].is_array(), "{}", e.name);
    }
    assert!(
        strings > 10 && codes > 10,
        "{strings} stdout strings, {codes} code strings"
    );
}

/// The compact listing writes no `json` and no `text` beside a `--json` (`stdout_note`), and no `stdout` at all for a json with no schema.
#[test]
fn a_json_stdout_is_said_once_in_the_compact_listing() {
    let doc = run(&["commands", "--json"]);
    assert!(doc["stdout_note"]
        .as_str()
        .is_some_and(|n| n.contains("json")));
    for (e, c) in entries().zip(doc["commands"].as_array().unwrap()) {
        let words: Vec<&str> = c
            .get("stdout")
            .map_or(vec![], |s| s.as_str().unwrap().split(' ').collect());
        assert!(
            !words.contains(&"json") && !words.contains(&""),
            "{}",
            e.name
        );
        assert!(
            !(words.contains(&"text") && words.contains(&"--json")),
            "{}",
            e.name
        );
        let full = stdout_of(c);
        assert_eq!(
            c.get("stdout").is_none(),
            full["format"] == "json" && full.get("schema").is_none(),
            "{}",
            e.name
        );
    }
}
