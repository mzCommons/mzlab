//! Tests of what stops the conversions of the queue (`conv_stop.rs`).

use super::{mzxml_file, queued};
use crate::conv_queue::Queue;

#[test]
fn what_the_user_gives_up_stops_and_no_longer_counts() {
    let c = Queue::with_workers(1);
    queued(&c, "a", "/s/a.raw", (1, 1));
    queued(&c, "b", "/s/b.raw", (1, 1));
    queued(&c, "c", "/s/c.raw", (1, 1));
    let a = c.inner.lock().unwrap().take_for_test();
    // one file leaves the list: its waiting job goes
    c.forget(Some("b"));
    assert_eq!(c.pending(), 2);
    // «Forget everything»: nothing waits, and the running one no longer counts (a quit does not ask)
    c.forget(None);
    assert_eq!(c.pending(), 0);
    assert!(c.list()["jobs"].as_array().unwrap().is_empty());
    assert!(!c.inner.lock().unwrap().can_take_for_test());
    // the same file given again waits for the old worker, then converts
    queued(&c, "a", "/s/a.raw", (1, 1));
    assert!(!c.inner.lock().unwrap().can_take_for_test());
    c.inner
        .lock()
        .unwrap()
        .finish_for_test(a, Err("err.flow.cancelled".into()));
    assert_eq!(c.list()["jobs"].as_array().unwrap().len(), 1);
    assert!(c.inner.lock().unwrap().can_take_for_test());
}

#[test]
fn cancel_stops_the_running_conversion_too() {
    let c = Queue::with_workers(1);
    queued(&c, "a", "/s/a.raw", (1, 1));
    let a = c.inner.lock().unwrap().take_for_test();
    c.cancel(None);
    assert_eq!(c.pending(), 0);
    assert_eq!(c.list()["jobs"][0]["state"], "cancelled");
    c.inner
        .lock()
        .unwrap()
        .finish_for_test(a, Err("err.flow.cancelled".into()));
    assert_eq!(c.list()["jobs"][0]["state"], "cancelled");
}

#[test]
fn a_stopped_conversion_writes_no_mzml() {
    let d = tempfile::tempdir().unwrap();
    let a = d.path().join("a.mzXML");
    mzxml_file(&a, 3);
    let out = d.path().join("out");
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
    let o = mzlab_cli::convert::run_stoppable(
        vec![
            a.to_string_lossy().into_owned(),
            "--out".into(),
            out.to_string_lossy().into_owned(),
        ],
        stop,
    );
    assert_ne!(o.code, 0);
    assert!(!out.join("a.mzML").exists());
}

#[test]
fn removing_a_file_or_clearing_everything_empties_the_queue() {
    let d = tempfile::tempdir().unwrap();
    let st = crate::State::new();
    st.set_data_folder(d.path().join("app"));
    st.set_index_folder(d.path().join("idx")).unwrap();
    st.set_convert_folder(d.path().join("mzml"));
    let rpc = |op: &str, p: serde_json::Value| st.rpc(op, &p, &[]).map(|_| ()).unwrap();
    // an index being built keeps the queue still, so the jobs are still there when the file leaves
    let busy = crate::conv_queue::Indexing::new();
    let (a, b) = (d.path().join("a.mzXML"), d.path().join("b.mzXML"));
    mzxml_file(&a, 3);
    mzxml_file(&b, 3);
    st.queue.add("a.mzXML", 0, &a);
    st.queue.add("b.mzXML", 0, &b);
    rpc("lr_remove", serde_json::json!({"name": "a.mzXML"}));
    assert_eq!(st.queue.pending(), 1);
    rpc("lr_clear", serde_json::json!({}));
    assert_eq!(st.queue.pending(), 0);
    drop(busy);
    assert_eq!(st.busy_jobs().convert, 0); // a quit asks nothing of them; the other counts are shared by the tests
}

#[test]
fn a_file_that_leaves_takes_its_mzml_and_delete_everything_empties_the_folder() {
    let d = tempfile::tempdir().unwrap();
    let st = crate::State::new();
    st.set_data_folder(d.path().join("app"));
    st.set_index_folder(d.path().join("idx")).unwrap();
    let cache = d.path().join("mzml");
    st.set_convert_folder(cache.clone());
    let a = d.path().join("a.mzXML");
    mzxml_file(&a, 3);
    let older = cache.join("older");
    std::fs::create_dir_all(&older).unwrap();
    let outputs = || std::fs::read_dir(&cache).unwrap().count();
    st.queue.add("a.mzXML", 0, &a);
    let end = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while st.queue.ready("a.mzXML").is_none() {
        assert!(std::time::Instant::now() < end, "{}", st.queue.list());
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(outputs(), 2);
    st.rpc("lr_remove", &serde_json::json!({"name": "a.mzXML"}), &[])
        .unwrap();
    assert_eq!(outputs(), 1);
    st.rpc("lr_clear", &serde_json::json!({}), &[]).unwrap();
    assert_eq!(outputs(), 0);
}
