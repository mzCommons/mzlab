//! The sample table of one case (tests/data/samples_parity/case.json) through the app: the route `lr_samples` that the page posts to `api/samples/…`
//! gives the experiments, times and findings of the case whatever the order of the names, like the CLI (tests/test_samples_parity.py) and the site
//! (tests_e2e/e2e_samples_parity.py).

use mzlab_core::json::{parse, write_value, Out, Value};
use mzlab_desktop::rpc::Answer;
use mzlab_desktop::State;
use serde_json::json;

fn app(st: &State, op: &str, body: &str) -> Value {
    match st.rpc("lr_samples", &json!({"cop": op, "body": body}), &[]) {
        Ok(Answer::Text(t)) => parse(t.as_bytes()).unwrap(),
        Ok(_) => panic!("{op}: not a text"),
        Err(e) => panic!("{op}: {e:?}"),
    }
}

fn text(v: &Value) -> String {
    let mut o = Out::default();
    write_value(&mut o, v);
    o.0
}

fn str_of<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(|x| x.str()).unwrap_or("")
}

/// The findings of `check`, one line each, with the file named by its path of the case.
fn found(answer: &Value, entries: &[Value], files: &[(&str, &str)]) -> Vec<String> {
    let warnings = answer.get("check").unwrap().get("warnings").unwrap().arr();
    let mut got: Vec<String> = warnings
        .iter()
        .map(|w| {
            let file = w.get("file").and_then(Value::f64);
            let name = file.map(|i| str_of(&entries[i as usize], "file"));
            let path = name.map(|n| files.iter().find(|f| f.1 == n).unwrap().0);
            format!("{} {} {:?}", str_of(w, "code"), str_of(w, "series"), path)
        })
        .collect();
    got.sort();
    got
}

fn expected(case: &Value) -> Vec<String> {
    let mut want: Vec<String> = case
        .get("checks")
        .unwrap()
        .arr()
        .iter()
        .map(|w| {
            let w = w.arr();
            let (code, series) = (w[0].str().unwrap(), w[1].str().unwrap());
            format!("{code} {series} {:?}", w[2].str())
        })
        .collect();
    want.sort();
    want
}

/// A number written in a name stays, and no two files of a replicate set (experiment, role, minutes) share one.
fn check_numbers(case: &Value, entries: &[Value], files: &[(&str, &str)]) {
    let mut seen = std::collections::HashSet::new();
    for e in entries {
        let path = files.iter().find(|f| f.1 == str_of(e, "file")).unwrap().0;
        let number = e.get("replicate").and_then(Value::f64).unwrap();
        if let Some(want) = case.get("written").unwrap().get(path) {
            assert_eq!(Some(number), want.f64(), "{path}");
        }
        if let Some(time) = e.get("time_min").and_then(Value::f64) {
            let set = (str_of(e, "series"), str_of(e, "kind"), time.to_bits());
            assert!(seen.insert((set, number.to_bits())), "{path}: {number}");
        }
    }
}

#[test]
fn the_app_reads_the_case_like_the_cli_and_the_site() {
    let source = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/data/samples_parity/case.json"
    ))
    .unwrap();
    let case = parse(source.as_bytes()).unwrap();
    // the names as the page sends them: the second file with a name already listed is renamed
    let files: Vec<(&str, &str)> = case
        .get("files")
        .unwrap()
        .arr()
        .iter()
        .map(|f| {
            let path = str_of(f, "path");
            let renamed = str_of(f, "renamed");
            let name = if renamed.is_empty() {
                path.rsplit('/').next().unwrap()
            } else {
                renamed
            };
            (path, name)
        })
        .collect();
    let st = State::new();
    let forward: Vec<usize> = (0..files.len()).collect();
    let backward: Vec<usize> = forward.iter().rev().copied().collect();
    for order in [forward, backward] {
        let list: Vec<_> = order
            .iter()
            .map(|&i| json!({"name": files[i].1, "sha256": "", "kind": ""}))
            .collect();
        let table = app(&st, "propose", &json!({ "files": list }).to_string());
        let entries = table.get("samples").unwrap().arr();
        assert_eq!(entries.len(), files.len());
        for e in entries {
            let path = files.iter().find(|f| f.1 == str_of(e, "file")).unwrap().0;
            let want = case.get("samples").unwrap().get(path).unwrap().arr();
            let time = e.get("time_min").and_then(Value::f64);
            let role = if str_of(e, "kind") == "sample" && time == Some(0.0) {
                "t0"
            } else {
                str_of(e, "kind")
            };
            assert_eq!(str_of(e, "series"), want[0].str().unwrap(), "{path}");
            assert_eq!(role, want[1].str().unwrap(), "{path}");
            assert_eq!(time, want[2].f64(), "{path}");
            assert_eq!(str_of(e, "matrix"), want[3].str().unwrap(), "{path}");
        }
        check_numbers(&case, entries, &files);
        // confirmed as the page does, the findings are those of the case
        let doc = text(&table).replace("\"time_confirmed\":false", "\"time_confirmed\":true");
        let answer = app(&st, "check", &format!("{{\"samples\":{doc}}}"));
        assert_eq!(found(&answer, entries, &files), expected(&case));
    }
}
