//! The cache of a run folder: running the same plan again in the same `--out` takes every step from the cache (`cached` in `prov/1`, `reused` on
//! stderr) with the same bytes; a changed parameter runs that step and what follows it only; `--fresh` runs everything; the desktop route keeps it too;
//! the lineage of a series keeps the place of each item, also when two items have the same bytes.

use std::path::Path;

use mzlab_core::json::{parse, Value};

use crate::flow::{FileRunner, Lineage};
use crate::flow_run_tests::{fixture, flow_run, folder, p};
use mzlab_core::step::DataType;

/// `instance -> cached` of the `prov.json` of `out` (`activity` is keyed by instance).
fn cached(out: &Path) -> Vec<(String, bool)> {
    let prov = parse(&std::fs::read(out.join("prov.json")).unwrap()).unwrap();
    let Some(Value::Obj(acts)) = prov.get("activity").cloned() else {
        panic!("no activity in prov.json")
    };
    let flag = |a: &Value| a.get("cached").and_then(Value::bool).unwrap_or(false);
    let list: Vec<(String, bool)> = acts.iter().map(|(k, a)| (k.clone(), flag(a))).collect();
    assert_eq!(list.len(), 4);
    list
}

/// The files the steps made (`plan.json`, `prov.json` and `report.json` aside).
fn made(out: &Path) -> Vec<(String, Vec<u8>)> {
    let skip = ["plan.json", "prov.json", "report.json"];
    folder(out)
        .into_iter()
        .filter(|(n, _)| !skip.contains(&n.as_str()))
        .collect()
}

/// One index of the series `idx`, kept and traced as `index_job` does.
fn index(r: &FileRunner, name: &str, bytes: &[u8], item: usize) -> mzlab_core::flow::Artifact {
    let p = r.work.join(format!("idx-{item}.mzidx"));
    std::fs::write(&p, bytes).unwrap();
    let a = r.keep(p, DataType::Mzidx).unwrap();
    let l = Lineage {
        name: name.into(),
        instance: "idx".into(),
        item: Some(item),
        ..Lineage::default()
    };
    r.trace(&a, l);
    a
}

/// Two items of one series with the same bytes share a lineage entry: the later one must not hide item 0 (`first_of_series`).
#[test]
fn a_repeated_file_keeps_item_0_the_first_of_its_series() {
    let d = std::env::temp_dir().join(format!("mzlab_series_first_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let r = FileRunner::new(&d, &d, None);
    let x = index(&r, "x.mzML", b"same bytes", 0);
    let y = index(&r, "y.mzML", b"other bytes", 1);
    index(&r, "x.mzML", b"same bytes", 2);
    let first = r.first_of_series(&y);
    let want = r.path(&x);
    let _ = std::fs::remove_dir_all(&d);
    assert_eq!(first, Some(want), "item 1 must read the profile of item 0");
}

#[test]
fn a_second_run_in_the_same_folder_reuses_every_step() {
    let (dir, _) = fixture("cache");
    let (plan, data, out) = (dir.join("plan.json"), dir.join("data"), dir.join("out"));
    let run = |extra: &[&str]| {
        let mut a = vec![p(&plan), "--in", p(&data), "--out", p(&out)];
        a.extend(extra);
        let o = flow_run(&a);
        assert_eq!(o.code, 0, "{}", o.stderr);
    };
    run(&[]);
    let first = made(&out);
    assert!(cached(&out).iter().all(|(_, c)| !c));
    assert!(out.join("cache").join("index.json").is_file());

    // the same plan again: every step from the cache, the same bytes
    run(&[]);
    assert!(cached(&out).iter().all(|(_, c)| *c), "{:?}", cached(&out));
    assert_eq!(made(&out), first);

    // a parameter of align: index and detect reused, align and gapfill run again
    run(&["--set", "ali.drop_artefacts=false"]);
    let c = cached(&out);
    let of = |id: &str| c.iter().find(|x| x.0 == id).unwrap().1;
    assert!(of("idx") && of("det") && !of("ali") && !of("gap"), "{c:?}");

    // back to the plan as written: --fresh runs everything and gives the bytes of the first run
    run(&["--fresh"]);
    assert!(cached(&out).iter().all(|(_, c)| !c));
    assert_eq!(made(&out), first);

    // a file of the folder changed by hand is not taken again
    std::fs::write(out.join("gap.mzfeat"), b"changed").unwrap();
    run(&[]);
    let c = cached(&out);
    assert!(
        !c.iter().find(|x| x.0 == "gap").unwrap().1 && c.iter().find(|x| x.0 == "ali").unwrap().1,
        "{c:?}"
    );
    assert_eq!(made(&out), first);

    // the route of the desktop keeps the cache of its folder too
    let text = std::fs::read(out.join("plan.json")).unwrap();
    let (_, prov) = crate::flow::run_plan_cached(&text, &data, &out, 1, None, Some(false)).unwrap();
    assert!(
        !prov.contains("\"error\"") && prov.matches("\"cached\":true").count() == 4,
        "{prov}"
    );

    // a caller told after each job sees every job once, all of them reused here
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::<(String, bool)>::new()));
    let log = seen.clone();
    let done: crate::flow::DoneFn = std::sync::Arc::new(move |id, _, _, cached, err| {
        assert!(err.is_none());
        log.lock().unwrap().push((id.to_string(), cached));
    });
    crate::flow::run_plan_notify(&text, &data, &out, 1, None, Some(false), Some(done)).unwrap();
    let seen = seen.lock().unwrap();
    assert!(seen.len() >= 4 && seen.iter().all(|x| x.1), "{seen:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Inputs with the same bytes (the samples of one `.wiff` share the hash of the file) keep their own entry: a second run gives each its own files.
#[test]
fn inputs_with_the_same_hash_are_not_taken_one_for_the_other() {
    let (dir, files) = fixture("cache_same_hash");
    let (plan, data, out) = (dir.join("plan.json"), dir.join("data"), dir.join("out"));
    for (name, _) in &files {
        std::fs::write(data.join(name), &files[0].1).unwrap();
    }
    let run = || {
        let o = flow_run(&[p(&plan), "--in", p(&data), "--out", p(&out)]);
        assert_eq!(o.code, 0, "{}", o.stderr);
    };
    run();
    let first = made(&out);
    run();
    assert!(cached(&out).iter().all(|(_, c)| *c), "{:?}", cached(&out));
    assert!(made(&out) == first, "the second run changed the files");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Two samples of one `.wiff` in a plan without a samples input, where nothing after the cache would notice a sample taken for the other.
#[test]
fn the_samples_of_one_wiff_keep_their_data_in_a_second_run() {
    let dir = std::env::temp_dir().join(format!("mzlab_cache_wiff_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    if !crate::convert_fixtures::wiff(&dir, "w", 2) {
        return;
    }
    let (plan, out) = (dir.join("plan.json"), dir.join("out"));
    let text = r#"{"format":"mzflow/2","inputs":[{"name":"w.wiff@1","type":"raw"},{"name":"w.wiff@2","type":"raw"}],"steps":[
        {"id":"cen","step":"spectra.centroid@1","in":{"source":["file:w.wiff@1","file:w.wiff@2"]}},
        {"id":"idx","step":"index.mzidx@1","in":{"source":"cen.mzml"}}]}"#;
    std::fs::write(&plan, text).unwrap();
    let run = || {
        let o = flow_run(&[p(&plan), "--in", p(&dir), "--out", p(&out)]);
        assert_eq!(o.code, 0, "{}", o.stderr);
        assert!(!out.join("samples.json").exists());
        made(&out)
    };
    let first = run();
    let indexes: Vec<_> = first
        .iter()
        .filter(|(n, _)| n.ends_with(".mzidx"))
        .collect();
    assert_eq!(indexes.len(), 2, "one index per sample");
    assert!(indexes[0].1 != indexes[1].1, "the two samples differ");
    assert!(run() == first, "the second run changed the files");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The detection measures what the plan leaves out: naming its default preset writes the values of the preset, so it is another run and the cache must
/// not give back the detection made without it (the parameters resolve the same, the bytes differ).
#[test]
fn naming_the_default_preset_runs_the_detection_again() {
    let (dir, _) = fixture("cache_preset");
    let (plan, data, out) = (dir.join("plan.json"), dir.join("data"), dir.join("out"));
    let run = || {
        let o = flow_run(&[p(&plan), "--in", p(&data), "--out", p(&out)]);
        assert_eq!(o.code, 0, "{}", o.stderr);
    };
    run();
    let first = std::fs::read(out.join("gap.mzfeat")).unwrap();
    let text = std::fs::read_to_string(&plan).unwrap();
    let named = text.replace(
        r#""step":"features.detect@3","#,
        r#""step":"features.detect@3","preset":"hr","#,
    );
    assert_ne!(named, text);
    std::fs::write(&plan, named).unwrap();
    run();
    let c = cached(&out);
    let of = |id: &str| c.iter().find(|x| x.0 == id).unwrap().1;
    assert!(of("idx") && !of("det") && !of("ali") && !of("gap"), "{c:?}");
    assert_ne!(std::fs::read(out.join("gap.mzfeat")).unwrap(), first);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_added_in_the_middle_does_not_run_the_others_again() {
    let (dir, files) = fixture("cache_middle");
    let (data, out) = (dir.join("data"), dir.join("out"));
    std::fs::create_dir_all(&out).unwrap();
    let base = std::fs::read_to_string(dir.join("plan.json")).unwrap();
    let run = |text: &str, log: &std::sync::Arc<std::sync::Mutex<Vec<(String, bool)>>>| {
        let log = log.clone();
        let done: crate::flow::DoneFn = std::sync::Arc::new(move |id, _, _, cached, err| {
            assert!(err.is_none(), "{err:?}");
            log.lock().unwrap().push((id.to_string(), cached));
        });
        crate::flow::run_plan_notify(
            text.as_bytes(),
            &data,
            &out,
            1,
            None,
            Some(false),
            Some(done),
        )
        .unwrap();
    };
    let first = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    run(&base, &first);
    assert!(first.lock().unwrap().iter().all(|x| !x.1));

    // a fourth file between the second and the third: the indexes of the other three come from the cache
    std::fs::write(data.join("s_t020.mzML"), crate::tests::mzml(20.0)).unwrap();
    assert_eq!(files.len(), 3);
    let wider = base
        .replace(
            r#"{"name":"s_t030.mzML","type":"raw"}"#,
            r#"{"name":"s_t020.mzML","type":"raw"},{"name":"s_t030.mzML","type":"raw"}"#,
        )
        .replace(
            r#""file:s_t010.mzML","file:s_t030.mzML""#,
            r#""file:s_t010.mzML","file:s_t020.mzML","file:s_t030.mzML""#,
        );
    assert_ne!(wider, base);
    let second = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    run(&wider, &second);
    let idx: Vec<bool> = second
        .lock()
        .unwrap()
        .iter()
        .filter(|x| x.0 == "idx")
        .map(|x| x.1)
        .collect();
    assert_eq!(idx.len(), 4);
    assert_eq!(idx.iter().filter(|c| **c).count(), 3, "{idx:?}");
    assert!(out.join("idx-s_t020.mzidx").is_file());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_probe_counts_the_steps_the_cache_would_give_back() {
    let (dir, _) = fixture("cache_probe");
    let (data, out) = (dir.join("data"), dir.join("out"));
    std::fs::create_dir_all(&out).unwrap();
    let text = std::fs::read(dir.join("plan.json")).unwrap();
    // nothing is cached yet: every step is to compute, and the probe leaves no index behind
    assert_eq!(crate::flow::probe_plan(&text, &data, &out).unwrap(), (0, 4));
    assert!(!out.join("cache").join("index.json").exists());

    crate::flow::run_plan_cached(&text, &data, &out, 1, None, Some(false)).unwrap();
    let index = std::fs::read(out.join("cache").join("index.json")).unwrap();
    assert_eq!(crate::flow::probe_plan(&text, &data, &out).unwrap(), (4, 0));

    // a parameter of align: index and detect are reused, align and gapfill are to compute
    let changed = String::from_utf8(text).unwrap().replace(
        r#""step":"features.align@1","#,
        r#""step":"features.align@1","params":{"drop_artefacts":false},"#,
    );
    assert!(changed.contains("drop_artefacts"));
    assert_eq!(
        crate::flow::probe_plan(changed.as_bytes(), &data, &out).unwrap(),
        (2, 2)
    );
    assert_eq!(
        std::fs::read(out.join("cache").join("index.json")).unwrap(),
        index
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The `.weak` files beside the `.mzfeatf` of `out`, by name.
fn weak_files(out: &Path) -> Vec<String> {
    let mut v: Vec<String> = made(out)
        .into_iter()
        .map(|(n, _)| n)
        .filter(|n| n.ends_with(".mzfeatf.weak"))
        .collect();
    v.sort();
    v
}

#[test]
fn a_detection_whose_weak_file_is_gone_or_broken_is_made_again() {
    let (dir, _) = fixture("cache_weak");
    let (plan, data, out) = (dir.join("plan.json"), dir.join("data"), dir.join("out"));
    let run = |extra: &[&str]| {
        let mut a = vec![p(&plan), "--in", p(&data), "--out", p(&out)];
        a.extend(extra);
        let o = flow_run(&a);
        assert_eq!(o.code, 0, "{}", o.stderr);
        let c = cached(&out);
        move |id: &str| c.iter().find(|x| x.0 == id).unwrap().1
    };
    // the run happens in `run`; the lookup of the cached steps it gives back is not needed here
    let _ = run(&[]);
    let (first, index) = (
        made(&out),
        std::fs::read(out.join("cache").join("index.json")).unwrap(),
    );
    let weak = weak_files(&out);
    assert_eq!(
        weak.len(),
        3,
        "the detection writes the weak candidates of each file"
    );

    // deleted: the detection runs again and gives the same files; the index of the cache keeps its bytes
    std::fs::remove_file(out.join(&weak[0])).unwrap();
    assert!(!run(&[])("det"));
    assert_eq!(made(&out), first);
    assert_eq!(
        std::fs::read(out.join("cache").join("index.json")).unwrap(),
        index
    );

    // truncated: the same
    let b = std::fs::read(out.join(&weak[1])).unwrap();
    std::fs::write(out.join(&weak[1]), &b[..b.len() / 2]).unwrap();
    assert!(!run(&[])("det"));
    assert_eq!(made(&out), first);

    // the weak tier off in the alignment: an intact weak file keeps the detection, and the table is the one of a fresh run
    let of = run(&["--set", "ali.weak_files=0"]);
    assert!(of("det") && !of("ali"));
    let table = std::fs::read(out.join("ali.mzfeat")).unwrap();
    let _ = run(&["--fresh", "--set", "ali.weak_files=0"]);
    assert_eq!(std::fs::read(out.join("ali.mzfeat")).unwrap(), table);

    // a file left out of the plan: its detection is forgotten with its weak candidates
    let text = std::fs::read_to_string(&plan).unwrap();
    let two = text
        .replace(r#",{"name":"s_t030.mzML","type":"raw"}"#, "")
        .replace(r#","file:s_t030.mzML""#, "");
    assert_ne!(two, text);
    std::fs::write(&plan, two).unwrap();
    let _ = run(&[]);
    assert!(!out.join("det-s_t030.mzfeatf").exists());
    assert_eq!(weak_files(&out), weak[..2].to_vec());
    let _ = std::fs::remove_dir_all(&dir);
}

/// A run killed after its first step keeps that step: the folder as it stands when the first job is told done (the state a SIGKILL leaves) runs again
/// with that job `cached`, the others made, the same bytes as a clean run and no temporary file left.
#[test]
fn a_run_killed_after_the_first_step_keeps_it() {
    use std::sync::{Arc, Mutex};
    let (dir, _) = fixture("cache_kill");
    let (data, clean, out, snap) = (
        dir.join("data"),
        dir.join("clean"),
        dir.join("out"),
        dir.join("snap"),
    );
    let plan = std::fs::read(dir.join("plan.json")).unwrap();
    let go = |to: &Path, done: crate::flow::DoneFn| {
        crate::flow::run_plan_notify(&plan, &data, to, 1, None, Some(false), Some(done)).unwrap();
    };
    go(&clean, Arc::new(|_, _, _, _, _| {}));
    type Seen = Arc<Mutex<Option<(String, Option<usize>)>>>;
    let first: Seen = Arc::new(Mutex::new(None));
    let (f, o, s) = (first.clone(), out.clone(), snap.clone());
    let at_first: crate::flow::DoneFn = Arc::new(move |id, item, _, _, _| {
        let mut f = f.lock().unwrap();
        if f.is_none() {
            *f = Some((id.to_string(), item));
            std::fs::create_dir_all(s.join("cache")).unwrap();
            for sub in ["", "cache"] {
                for e in std::fs::read_dir(o.join(sub)).unwrap() {
                    let p = e.unwrap().path();
                    if p.is_file() {
                        std::fs::copy(&p, s.join(sub).join(p.file_name().unwrap())).unwrap();
                    }
                }
            }
        }
    });
    go(&out, at_first);
    let first = first.lock().unwrap().clone().unwrap();
    let log = Arc::new(Mutex::new(Vec::new()));
    let l = log.clone();
    go(
        &snap,
        Arc::new(move |id, item, _, cached, _| {
            l.lock().unwrap().push((id.to_string(), item, cached));
        }),
    );
    let log = log.lock().unwrap().clone();
    let hits: Vec<_> = log.iter().filter(|x| x.2).collect();
    assert_eq!(hits.len(), 1, "{log:?}");
    assert_eq!((hits[0].0.clone(), hits[0].1), first, "{log:?}");
    assert_eq!(made(&snap), made(&clean));
    for sub in ["", "cache"] {
        for e in std::fs::read_dir(snap.join(sub)).unwrap() {
            let n = e.unwrap().file_name().to_string_lossy().into_owned();
            assert!(!n.ends_with(".part"), "temporary file left: {n}");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// An index that is not JSON (cut short by a full disk, edited by hand) is not an empty cache without a word: the run says it starts again.
#[test]
fn an_unreadable_index_is_said_and_the_run_starts_again() {
    use crate::flow_cache::Cache;
    let (dir, _) = fixture("cache_bad_index");
    let (plan, data, out) = (dir.join("plan.json"), dir.join("data"), dir.join("out"));
    let args = [p(&plan), "--in", p(&data), "--out", p(&out)];
    assert_eq!(flow_run(&args).code, 0);
    let index = out.join("cache").join("index.json");
    let (_, note) = Cache::open_noting(&out, false);
    assert!(note.is_none(), "{note:?}");
    std::fs::write(&index, b"{\"entries\":[").unwrap();
    let (_, note) = Cache::open_noting(&out, false);
    assert!(note.unwrap().contains("index.json cannot be read"));
    let (_, note) = Cache::open_noting(&out, true);
    assert!(note.is_none(), "--fresh never reads the index");
    let o = flow_run(&args);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(cached(&out).iter().all(|(_, c)| !c));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn only_a_supported_cache_format_can_reuse_valid_entries() {
    let (dir, _) = fixture("cache_format");
    let (plan, data, out) = (dir.join("plan.json"), dir.join("data"), dir.join("out"));
    let args = [p(&plan), "--in", p(&data), "--out", p(&out)];
    let run = |reuse: bool| {
        let o = flow_run(&args);
        assert_eq!(o.code, 0, "{}", o.stderr);
        assert!(cached(&out).iter().all(|(_, c)| *c == reuse));
    };
    run(false);
    let index = out.join("cache/index.json");
    for format in [None, Some("mzflow-cache/999")] {
        let mut doc: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&index).unwrap()).unwrap();
        assert!(!doc["entries"].as_array().unwrap().is_empty());
        doc.as_object_mut().unwrap().remove("format");
        if let Some(name) = format {
            doc["format"] = name.into();
        }
        std::fs::write(&index, doc.to_string()).unwrap();
        let (_, note) = crate::flow_cache::Cache::open_noting(&out, false);
        assert!(note.unwrap().contains("format"));
        run(false);
        run(true);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn input_type_changes_the_identity_even_for_the_same_bytes_and_label() {
    use crate::flow_cache::input_identity;
    let mut a = mzlab_core::flow::Artifact {
        sha256: "ab".repeat(32),
        bytes: 10,
        ty: DataType::Raw,
        label: Some("sample".into()),
    };
    let raw = input_identity("input", &a, None);
    a.ty = DataType::Mzml;
    assert_ne!(raw, input_identity("input", &a, None));
}

#[test]
fn a_damaged_second_output_invalidates_the_entry_until_rebuilt() {
    let (dir, _) = fixture("cache_second_output");
    let (plan, data, out) = (dir.join("plan.json"), dir.join("data"), dir.join("out"));
    let run = |reuse: bool| {
        let o = flow_run(&[p(&plan), "--in", p(&data), "--out", p(&out)]);
        assert_eq!(o.code, 0, "{}", o.stderr);
        let steps = cached(&out);
        assert!(!steps.is_empty() && steps.iter().all(|(_, c)| *c == reuse));
    };
    run(false);
    let index = out.join("cache/index.json");
    let mut doc: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&index).unwrap()).unwrap();
    for entry in doc["entries"].as_array_mut().unwrap() {
        entry["extra"] = serde_json::json!({"port": "side", "file": "side.csv"});
    }
    std::fs::write(index, doc.to_string()).unwrap();
    run(false);
    run(true);
    let _ = std::fs::remove_dir_all(&dir);
}

#[path = "flow_cache_invalid_tests.rs"]
mod invalid;
