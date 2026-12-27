//! `file convert --dry-run` predicts the real run: the files that fail are named with the run's own cause and exit 1, a dry and a real item have the
//! same keys and path form, `error/1` carries counts instead of joined stderr, and a note that every sample repeats is said once.

use std::path::Path;

use mzlab_core::json::{parse, Value};

use crate::convert_fixtures::{folder, makers};
use crate::convert_report::{summary, Info, Item};
use crate::convert_tests::convert;
use crate::flow_run_tests::p;

/// The `report` of an `error/1`, or the document itself, as JSON.
fn doc(stdout: &[u8]) -> Value {
    let v = parse(stdout).expect("json");
    v.get("report").cloned().unwrap_or(v)
}

fn keys(item: &Value) -> Vec<String> {
    let mut k: Vec<String> = item.entries().iter().map(|(k, _)| k.to_string()).collect();
    k.sort();
    k
}

fn item_of<'a>(d: &'a Value, input: &str) -> &'a Value {
    d.get("items")
        .unwrap()
        .arr()
        .iter()
        .find(|i| {
            i.get("input")
                .and_then(|v| v.str())
                .is_some_and(|s| s.ends_with(input))
        })
        .unwrap_or_else(|| panic!("no item for {input}"))
}

#[test]
fn the_dry_run_names_the_file_that_will_fail_and_exits_1() {
    let dir = folder("dry_fail");
    let src = makers(&dir, true);
    let o = convert(&[p(&src), "--out", p(&dir.join("o")), "--dry-run", "--json"]);
    assert_eq!(o.code, 1, "{}", o.stderr);
    let d = doc(&o.stdout);
    assert_eq!(d.get("dry_run").and_then(|v| v.bool()), Some(true));
    let bad = item_of(&d, "broken.raw");
    assert_eq!(
        bad.get("error").and_then(|v| v.str()),
        Some("err.file.notThisFormat")
    );
    assert!(item_of(&d, "a.mzXML").get("error").is_none());
    assert!(o.stderr.contains("1 of 3 would fail (2 would be written)"));
    assert!(!dir.join("o").exists(), "a dry run writes nothing");
}

#[test]
fn a_dry_item_and_a_real_item_say_the_same_things() {
    let dir = folder("dry_real");
    let src = makers(&dir, true);
    let (dry_out, out) = (dir.join("dry"), dir.join("real"));
    let dry = convert(&[p(&src), "--out", p(&dry_out), "--dry-run", "--json"]);
    let real = convert(&[p(&src), "--out", p(&out), "--json"]);
    assert_eq!((dry.code, real.code), (1, 1));
    let (dd, rd) = (doc(&dry.stdout), doc(&real.stdout));
    // the failed file: identical item but for nothing
    let (a, b) = (item_of(&dd, "broken.raw"), item_of(&rd, "broken.raw"));
    assert_eq!(keys(a), keys(b));
    for k in ["input", "error", "cause", "label", "reader", "input_bytes"] {
        assert_eq!(a.get(k), b.get(k), "{k}");
    }
    // a written file: the keys of the dry item are all in the real one, and the output is the same absolute path
    let (a, b) = (item_of(&dd, "a.mzXML"), item_of(&rd, "a.mzXML"));
    let real_keys = keys(b);
    assert!(
        keys(a).iter().all(|k| real_keys.contains(k)),
        "{:?}",
        keys(a)
    );
    let (oa, ob) = (
        a.get("output").unwrap().str().unwrap(),
        b.get("output").unwrap().str().unwrap(),
    );
    assert!(Path::new(oa).is_absolute() && Path::new(ob).is_absolute());
    assert_eq!(
        Path::new(oa)
            .strip_prefix(dry_out.canonicalize().unwrap_or(dry_out))
            .unwrap(),
        Path::new(ob)
            .strip_prefix(out.canonicalize().unwrap())
            .unwrap()
    );
    // and the same sample ids
    assert_eq!(a.get("sample_id"), b.get("sample_id"));
}

#[test]
fn a_dry_run_into_a_new_folder_says_an_absolute_out() {
    let dir = folder("dry_abs");
    let src = makers(&dir, false);
    let o = convert(&[p(&src), "--out", p(&dir.join("new")), "--dry-run", "--json"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let d = doc(&o.stdout);
    assert!(Path::new(d.get("out").unwrap().str().unwrap()).is_absolute());
    assert!(Path::new(item_of(&d, "a.mzXML").get("output").unwrap().str().unwrap()).is_absolute());
}

#[test]
fn error_1_of_a_failed_run_has_counts_not_the_joined_stderr() {
    let dir = folder("dry_error1");
    let src = makers(&dir, true);
    for extra in [&["--dry-run"][..], &[][..]] {
        let e = dir.join("e");
        let mut a = vec![p(&src), "--out", p(&e), "--json"];
        a.extend_from_slice(extra);
        let v = parse(&convert(&a).stdout).unwrap();
        assert_eq!(v.get("schema").and_then(|x| x.str()), Some("error/1"));
        let params = v.get("params").unwrap();
        assert_eq!(params.get("failed").and_then(|x| x.str()), Some("1"));
        assert_eq!(params.get("total").and_then(|x| x.str()), Some("3"));
        assert!(params.get("message").is_none());
        let m = v.get("message").and_then(|x| x.str()).unwrap();
        assert!(
            m.starts_with("1 of 3 ") && !m.contains('\n') && !m.contains("broken.raw"),
            "{m}"
        );
    }
}

#[test]
fn a_note_that_every_sample_repeats_is_said_once() {
    let info = |id| {
        Box::new(Info {
            label: format!("f.wiff@{id}"),
            sample_id: Some(id),
            reader: None,
            input_bytes: 0,
            empty: false,
        })
    };
    let done = |id| Item::Done {
        input: "f.wiff".into(),
        output: format!("o/f-{id}.mzML"),
        info: info(id),
        sha256: String::new(),
        spectra: 1,
        seconds: 0.0,
        skipped: false,
        conv: None,
        notes: vec![mzlab_core::json::parse(br#"{"key":"meta.missing","place":"Log"}"#).unwrap()],
        flagged: None,
        lost: None,
        spectrum_type: None,
        dad_delay: None,
        rename: None,
    };
    let o = summary(&[done(1), done(2), done(3)], Path::new("o"), false);
    assert_eq!(o.stderr.matches("note: f.wiff:").count(), 1, "{}", o.stderr);
}

#[test]
fn an_out_that_names_an_mzml_file_is_refused_and_writes_nothing() {
    let d = tempfile::tempdir().unwrap();
    let input = d.path().join("run.raw");
    std::fs::write(&input, b"invented").unwrap();
    let out = d.path().join("run.mzML");
    let (i, o) = (input.display().to_string(), out.display().to_string());
    for extra in [&[][..], &["--dry-run"]] {
        let r = convert(&[&[i.as_str(), "--out", o.as_str()], extra].concat());
        assert_eq!(r.code, 2, "{}", r.stderr);
        assert!(r.stderr.contains("--out is a folder"), "{}", r.stderr);
        let hint = format!("hint: --out {}", d.path().display());
        assert!(r.stderr.contains(&hint), "{}", r.stderr);
        assert!(!out.exists());
    }
    // a folder that has such a name is still a folder
    std::fs::create_dir(&out).unwrap();
    assert_ne!(convert(&[&i, "--out", &o]).code, 2);
}

#[test]
fn batch_log_orders_discovered_runs_but_not_explicit_inputs() {
    let tmp = tempfile::tempdir().unwrap();
    let batch = tmp.path().join("acquisition.b");
    let runs = ["a.d", "b.D", "c.d"].map(|name| batch.join(name));
    for run in &runs {
        std::fs::create_dir_all(run).unwrap();
    }
    std::fs::write(
        batch.join("BatchLog.csv"),
        "File Name\nc.D\nmissing.d\na.d\nc.d\n",
    )
    .unwrap();
    let gather = |paths: &[std::path::PathBuf]| {
        crate::convert_scan::gather(paths, &tmp.path().join("out"), false)
            .unwrap()
            .0
    };
    let [a, b, c] = &runs;
    assert_eq!(gather(&[batch]), [c.clone(), a.clone(), b.clone()]);
    assert_eq!(gather(&runs), runs);
}
