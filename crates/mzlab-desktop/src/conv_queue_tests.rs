//! Tests of the conversion queue (`conv_queue.rs`) on small synthetic files.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::conv_queue::{dataset_root, Indexing, Queue};

#[path = "../../mzlab-lettori/tests/common/mzxml.rs"]
mod mzxml;

// the helpers the included encoder asks of its parent
fn b64(b: &[u8]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for c in b.chunks(3) {
        let n = c
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, x)| n | u32::from(*x) << (16 - 8 * i));
        for i in 0..=c.len() {
            s.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
        s.push_str(&"==="[..3 - c.len()]);
    }
    s
}

fn zlib(b: &[u8]) -> Vec<u8> {
    b.to_vec()
}

#[allow(dead_code)]
fn file_set(name: &str, byte: Vec<u8>) -> mzlab_core::readers::FileSet {
    mzlab_core::readers::FileSet {
        members: vec![mzlab_core::readers::Member {
            name: name.into(),
            dim: byte.len() as u64,
            data: Box::new(byte),
            sha1: None,
        }],
    }
}

/// A small mzXML of the first `n` scans of the synthetic run of the tests of `mzlab-lettori`.
fn mzxml_file(path: &Path, n: usize) {
    let scans: Vec<_> = mzxml::run().into_iter().take(n).collect();
    let o = mzxml::Opz {
        zlib: false,
        ..mzxml::FLAT
    };
    std::fs::write(path, mzxml::mzxml(&scans, o)).unwrap();
}

fn wait(c: &Queue, name: &str, state: &str) {
    for _ in 0..600 {
        if c.list()["jobs"]
            .as_array()
            .unwrap()
            .iter()
            .any(|j| j["name"] == name && j["state"] == state)
        {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("{name} never reached {state}: {}", c.list());
}

#[test]
fn two_files_give_the_bytes_of_the_command_line_and_cancel_stops_the_second() {
    let _ev = crate::job_signal::EVENTS
        .lock()
        .unwrap_or_else(|e| e.into_inner()); // these jobs raise the icon's failure flag
    let d = tempfile::tempdir().unwrap();
    let (a, b) = (d.path().join("a.mzXML"), d.path().join("b.mzXML"));
    mzxml_file(&a, 4);
    mzxml_file(&b, 3);
    let c = Queue::with_workers(1);
    c.set_folder(d.path().join("cache"));
    // an index being built keeps the queue still until the second file is stopped
    let busy = Indexing::new();
    c.add("a.mzXML", 0, &a);
    c.add("b.mzXML", 0, &b);
    c.cancel(Some("b.mzXML"));
    drop(busy);
    wait(&c, "a.mzXML", "done");
    wait(&c, "b.mzXML", "cancelled");
    // the first stays, ready; the second was never converted
    let got = c.ready("a.mzXML").expect("the first file is ready");
    assert!(c.ready("b.mzXML").is_none());
    let cli = d.path().join("cli");
    let o = mzlab_cli::convert::run(vec![
        a.to_string_lossy().into_owned(),
        "--out".into(),
        cli.to_string_lossy().into_owned(),
    ]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert_eq!(
        std::fs::read(&got).unwrap(),
        std::fs::read(cli.join("a.mzML")).unwrap()
    );
    // saving puts the ready files in one folder
    let to = d.path().join("saved");
    assert_eq!(c.save(&to, &HashMap::new()).unwrap().saved, 1);
    assert_eq!(
        std::fs::read(to.join("a.mzML")).unwrap(),
        std::fs::read(&got).unwrap()
    );
    // a changed dataset is not ready any more
    mzxml_file(&a, 5);
    assert!(c.ready("a.mzXML").is_none());
}

#[test]
fn pending_conversions_count_until_they_end() {
    let d = tempfile::tempdir().unwrap();
    let a = d.path().join("a.mzXML");
    mzxml_file(&a, 3);
    let c = Queue::with_workers(1);
    c.set_folder(d.path().join("cache"));
    assert_eq!(c.pending(), 0);
    // an index build keeps the queue still, so the job stays queued and counts
    let hold = Indexing::new();
    c.add("a.mzXML", 0, &a);
    assert_eq!(c.pending(), 1);
    assert!(crate::busy::jobs(c.pending()).total() >= 2);
    drop(hold);
    wait(&c, "a.mzXML", "done");
    assert_eq!(c.pending(), 0);
}

#[test]
fn a_file_that_cannot_be_converted_fails_with_its_cause() {
    let _ev = crate::job_signal::EVENTS
        .lock()
        .unwrap_or_else(|e| e.into_inner()); // these jobs raise the icon's failure flag
    let d = tempfile::tempdir().unwrap();
    let bad = d.path().join("broken.raw");
    std::fs::write(&bad, b"not a raw file at all").unwrap();
    let c = Queue::with_workers(1);
    c.set_folder(d.path().join("cache"));
    c.add("broken.raw", 0, &bad);
    wait(&c, "broken.raw", "failed");
    assert!(!c.list()["jobs"][0]["error"].as_str().unwrap().is_empty());
}

#[test]
fn the_root_of_a_dataset_is_found_from_its_members() {
    let m = vec![(
        "x.D/AcqData/MSScan.bin".to_string(),
        PathBuf::from("/s/x.D/AcqData/MSScan.bin"),
    )];
    assert_eq!(dataset_root(&m), Some(PathBuf::from("/s/x.D")));
    let w = vec![
        ("x.wiff.scan".to_string(), PathBuf::from("/s/x.wiff.scan")),
        ("x.wiff".to_string(), PathBuf::from("/s/x.wiff")),
    ];
    assert_eq!(dataset_root(&w), Some(PathBuf::from("/s/x.wiff")));
    // a Bruker data file kept alone is its own dataset, not the folder it is in; inside its `.d` the folder is
    for (name, at, root) in [
        ("x.d/analysis.yep", "/s/x.yep", "/s/x.yep"),
        ("x.d/analysis.baf", "/s/x.d/analysis.baf", "/s/x.d"),
    ] {
        let m = vec![(name.to_string(), PathBuf::from(at))];
        assert_eq!(dataset_root(&m), Some(PathBuf::from(root)), "{at}");
    }
}

fn queued(c: &Queue, name: &str, root: &str, stamp: (u64, u64)) {
    c.enqueue(name, 0, Path::new(root), Some(stamp));
}

#[test]
fn a_job_replaced_while_it_runs_cannot_corrupt_the_queue() {
    let c = Queue::with_workers(2);
    queued(&c, "a", "/s/a.raw", (1, 1));
    queued(&c, "b", "/s/b.raw", (1, 1));
    let a = c.inner.lock().unwrap().take_for_test();
    // the dataset of `a` changes while it runs: the old job leaves the front, the list shifts
    queued(&c, "a", "/s/a.raw", (2, 2));
    c.inner
        .lock()
        .unwrap()
        .finish_for_test(a, Ok(vec![PathBuf::from("old.mzML")]));
    // no panic, the stale result is dropped, the others are untouched
    let rows = c.list();
    let rows = rows["jobs"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|r| r["state"] == "queued"), "{rows:?}");
    assert!(c.ready("a").is_none());
}

#[test]
fn a_new_job_of_a_running_dataset_waits_for_it() {
    let c = Queue::with_workers(2);
    queued(&c, "a", "/s/a.raw", (1, 1));
    let first = c.inner.lock().unwrap().take_for_test();
    queued(&c, "a", "/s/a.raw", (2, 2));
    // one output folder: the second worker must not start the same dataset
    assert!(!c.inner.lock().unwrap().can_take_for_test());
    c.inner.lock().unwrap().finish_for_test(first, Ok(vec![]));
    assert!(c.inner.lock().unwrap().can_take_for_test());
}

#[test]
fn the_stamp_covers_every_member_of_a_dataset() {
    let d = tempfile::tempdir().unwrap();
    let wiff = d.path().join("x.wiff");
    std::fs::write(&wiff, b"w").unwrap();
    std::fs::write(d.path().join("x.wiff.scan"), b"1234").unwrap();
    let before = crate::conv_stamp::stamp(&wiff).unwrap();
    std::fs::write(d.path().join("x.wiff.scan"), b"12345678").unwrap();
    assert_ne!(crate::conv_stamp::stamp(&wiff), Some(before));
    let dd = d.path().join("y.D");
    std::fs::create_dir_all(dd.join("AcqData")).unwrap();
    std::fs::write(dd.join("AcqData/MSScan.bin"), b"ab").unwrap();
    let before = crate::conv_stamp::stamp(&dd).unwrap();
    std::fs::write(dd.join("AcqData/MSScan.bin"), b"abcd").unwrap();
    assert_ne!(crate::conv_stamp::stamp(&dd), Some(before));
}

#[test]
fn old_samples_are_removed_only_when_the_dataset_changed() {
    let d = tempfile::tempdir().unwrap();
    let a = d.path().join("a.mzXML");
    mzxml_file(&a, 4);
    let out = d.path().join("out");
    std::fs::create_dir_all(&out).unwrap();
    let stray = out.join("a-7.mzML");
    std::fs::write(&stray, b"old").unwrap();
    let st = crate::conv_stamp::stamp(&a);
    let files = crate::conv_run::convert_fresh(&a, &out, st, &Default::default())
        .unwrap()
        .files;
    assert_eq!(files.len(), 1, "{files:?}");
    assert!(!stray.exists());
    // the same bytes again keep what is there (the cache of a second run)
    std::fs::write(&stray, b"kept").unwrap();
    crate::conv_run::convert_fresh(&a, &out, st, &Default::default()).unwrap();
    assert!(stray.exists());
}

#[test]
fn an_index_that_starts_just_after_queueing_holds_the_job_back() {
    let d = tempfile::tempdir().unwrap();
    let a = d.path().join("a.mzXML");
    mzxml_file(&a, 3);
    // a long re-check pause keeps the worker inside its window however slow the machine is, so the order is fixed:
    // job queued, then the index starts, then the worker re-checks
    let c = Queue::with_recheck(3000);
    c.set_folder(d.path().join("cache"));
    c.add("a.mzXML", 0, &a);
    let busy = Indexing::new();
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(c.list()["jobs"][0]["state"], "queued");
    drop(busy);
    wait(&c, "a.mzXML", "done");
}

/// A budget that gives each conversion less than its share runs fewer at once, and the page gets the very notice `mzlab-cli file convert` prints.
#[test]
fn a_small_budget_converts_fewer_datasets_at_once_with_the_notice_of_the_cli() {
    let d = tempfile::tempdir().unwrap();
    let c = Queue::with_budget(128.0);
    c.set_folder(d.path().join("cache"));
    let wanted = mzlab_core::budget_auto::convert_wanted();
    assert_eq!(c.limit(), 1);
    // an index being built keeps the three datasets queued
    let busy = Indexing::new();
    for n in ["a.mzXML", "b.mzXML", "c.mzXML"] {
        c.add(n, 0, &d.path().join(n));
    }
    let list = c.list();
    let cli = mzlab_cli::convert::fewer_workers(128.0, wanted);
    assert_eq!(cli.is_some(), wanted > 1);
    match (&cli, list.get("notice")) {
        (Some(n), Some(page)) => {
            assert_eq!(page["key"], n.key);
            for (k, v) in &n.params {
                assert_eq!(page["params"][k], v.as_str(), "{k}");
            }
            assert_eq!(page["params"].as_object().unwrap().len(), n.params.len());
        }
        (None, None) => {}
        (cli, page) => panic!("CLI {cli:?}, page {page:?}"),
    }
    c.cancel(None);
    drop(busy);
    // the budget of a large computer runs the default and says nothing
    let big = Queue::with_budget(8192.0);
    assert_eq!(big.limit(), wanted);
    assert!(big.list().get("notice").is_none());
}

#[test]
fn saving_names_each_file_as_the_page_asks_and_never_outside_the_folder() {
    let d = tempfile::tempdir().unwrap();
    let (a, b) = (d.path().join("a.mzXML"), d.path().join("b.mzXML"));
    mzxml_file(&a, 3);
    mzxml_file(&b, 4);
    let c = Queue::with_workers(1);
    c.set_folder(d.path().join("cache"));
    c.add("a.mzXML", 0, &a);
    c.add("b.mzXML", 0, &b);
    wait(&c, "a.mzXML", "done");
    wait(&c, "b.mzXML", "done");
    // a name the route `mzml_names` gave for a sample (not the cache's name, which is the file's); a name that is a path is refused
    let asked = "Blank.mzML".to_string();
    let names = HashMap::from([
        ("a.mzXML".to_string(), asked.clone()),
        ("b.mzXML".to_string(), "../escape.mzML".to_string()),
    ]);
    let to = d.path().join("saved");
    let cache_name = c.ready("a.mzXML").unwrap().file_name().unwrap().to_owned();
    assert_ne!(
        asked.as_str(),
        cache_name.to_string_lossy(),
        "the test must ask for a name other than the cache's"
    );
    let r = c.save(&to, &names).unwrap();
    assert_eq!(r.saved, 2);
    assert_eq!(r.own, ["b.mzML"], "the refused name is said, not dropped");
    assert!(r.kept.is_empty());
    assert_eq!(
        std::fs::read(to.join(&asked)).unwrap(),
        std::fs::read(c.ready("a.mzXML").unwrap()).unwrap()
    );
    assert!(
        !to.join(&cache_name).exists(),
        "saved under the asked name only"
    );
    assert!(
        to.join("b.mzML").is_file(),
        "the refused name keeps its own"
    );
    assert!(!d.path().join("escape.mzML").exists());
    // a second save of the same files is the same files; another file under a name already there is never replaced, and is said
    let again = c.save(&to, &names).unwrap();
    assert_eq!((again.saved, again.kept.len()), (2, 0));
    // (a hard link shares its bytes with the cache: the user's own file takes its place by name)
    std::fs::remove_file(to.join(&asked)).unwrap();
    std::fs::write(to.join(&asked), b"mine").unwrap();
    let kept = c.save(&to, &names).unwrap();
    assert_eq!((kept.saved, kept.kept.clone()), (1, vec![asked.clone()]));
    assert_eq!(std::fs::read(to.join(&asked)).unwrap(), b"mine");
}

#[test]
fn one_failed_sample_does_not_withhold_the_good_one() {
    let _ev = crate::job_signal::EVENTS
        .lock()
        .unwrap_or_else(|e| e.into_inner()); // these jobs raise the icon's failure flag
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("two.wiff");
    std::fs::write(&root, b"x").unwrap();
    let good = d.path().join("two-1.mzML");
    std::fs::write(&good, b"<mzML/>").unwrap();
    let c = Queue::with_workers(1);
    let st = crate::conv_stamp::stamp(&root);
    c.enqueue("good", 1, &root, st);
    c.enqueue("bad", 2, &root, st);
    let mut g = c.inner.lock().unwrap();
    let id = g.take_for_test();
    g.finish_partial_for_test(
        id,
        vec![good.clone()],
        vec![("two@2".into(), "err.reader.unreadable".into())],
    );
    drop(g);
    assert_eq!(c.ready("good"), Some(good));
    assert!(c.ready("bad").is_none());
    let rows = c.list();
    let rows = rows["jobs"].as_array().unwrap();
    assert_eq!(rows[0]["state"], "done");
    assert_eq!(rows[1]["state"], "failed");
    assert_eq!(rows[1]["error"], "err.reader.unreadable");
}

#[test]
fn a_run_with_no_report_fails_the_whole_dataset_with_its_cause() {
    let _ev = crate::job_signal::EVENTS
        .lock()
        .unwrap_or_else(|e| e.into_inner()); // these jobs raise the icon's failure flag
                                             // a missing input (exit 4) and a plan that is not valid (exit 3) print no convert/1 report: both are failures
    let d = tempfile::tempdir().unwrap();
    let e = crate::conv_run::convert_fresh(
        &d.path().join("missing.raw"),
        &d.path().join("o"),
        None,
        &Default::default(),
    );
    assert!(e.err().is_some_and(|m| !m.is_empty()));
}

/// The queue enters at `conv_add`, which takes the picked files one by one: an mzML (no maker dataset behind it) queues nothing and fails nothing,
/// as `mzlab-cli file convert FOLDER` leaves an mzML of a folder aside.
#[test]
fn an_mzml_added_to_the_queue_is_left_aside() {
    let st = crate::engine::State::new();
    assert!(st.conv_add(&serde_json::json!({"name": "c.mzML"})).is_ok());
    let jobs = st.queue.list()["jobs"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert!(jobs.is_empty(), "{jobs:?}");
}

#[test]
fn a_cause_is_found_by_the_label_of_its_sample_not_by_order() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("three.wiff");
    std::fs::write(&root, b"x").unwrap();
    let c = Queue::with_workers(1);
    let st = crate::conv_stamp::stamp(&root);
    for (n, i) in [("a", 1), ("b", 2), ("c", 3)] {
        c.enqueue(n, i, &root, st);
    }
    let mut g = c.inner.lock().unwrap();
    let id = g.take_for_test();
    // reported in the opposite order to the ids
    let causes = vec![
        ("x.wiff@3".to_string(), "cause three".to_string()),
        ("x.wiff@2".to_string(), "cause two".to_string()),
    ];
    g.finish_partial_for_test(id, vec![d.path().join("x-1.mzML")], causes);
    let job = &g.jobs[0];
    assert_eq!(crate::conv_run::cause_of(job, 2), "cause two");
    assert_eq!(crate::conv_run::cause_of(job, 3), "cause three");
}

#[test]
fn failed_reconversion_keeps_the_previous_file_without_a_success_marker() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("sample.mzXML");
    let out = dir.path().join("out");
    std::fs::create_dir(&out).unwrap();
    let convert = || {
        crate::conv_run::convert_fresh(
            &input,
            &out,
            crate::conv_stamp::stamp(&input),
            &Default::default(),
        )
    };
    mzxml_file(&input, 4);
    // A previous app build may have cached an mzML without a CLI ownership table.
    std::fs::write(out.join("sample.mzML"), b"legacy").unwrap();
    let path = convert().unwrap().files.remove(0);
    let original = std::fs::read(&path).unwrap();
    let queued = crate::conv_stamp::stamp(&input);
    std::fs::write(&input, b"broken").unwrap();
    assert!(crate::conv_run::convert_fresh(&input, &out, queued, &Default::default()).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), original);
    assert!(!out.join(".stamp").exists());
    if let Ok(result) = convert() {
        assert!(result.files.is_empty());
    }
    assert_eq!(std::fs::read(&path).unwrap(), original);
    assert!(!out.join(".stamp").exists());
    mzxml_file(&input, 5);
    assert_eq!(convert().unwrap().files, [path]);
    assert!(out.join(".stamp").exists());
}

/// The report names the files by the resolved folder: another text than the folder the app gave (a link, `\\?\` on Windows), the same files.
#[cfg(unix)]
#[test]
fn a_folder_reached_through_a_link_keeps_the_file_just_made() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("sample.mzXML");
    let (real, out) = (dir.path().join("real"), dir.path().join("link"));
    std::fs::create_dir(&real).unwrap();
    std::os::unix::fs::symlink(&real, &out).unwrap();
    std::fs::write(real.join("old.mzML"), b"of the bytes before").unwrap();
    mzxml_file(&input, 4);
    let done = crate::conv_run::convert_fresh(
        &input,
        &out,
        crate::conv_stamp::stamp(&input),
        &Default::default(),
    );
    assert!(done.unwrap().files[0].is_file());
    assert!(!real.join("old.mzML").exists());
}

#[path = "conv_stop_tests.rs"]
mod stop_tests;
