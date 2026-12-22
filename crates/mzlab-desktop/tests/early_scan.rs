//! `natscan`: one scan of a maker's sample straight from the file, before its index is built (`early.rs`). The bytes are those of
//! `mzlab_core::early_scan::bytes` on a reader of the same file (whose points the engine's tests pin to the index's own), before `lr_index` and
//! after it; with no scan named it is the first scan of the provisional TIC; a file written again under the same path is read anew.
#[path = "../../mzlab-lettori/tests/common/thermo.rs"]
mod thermo;

use mzlab_core::readers::{FileSet, Limits, Member};
use mzlab_desktop::rpc::Answer;
use mzlab_desktop::State;
use serde_json::{json, Value};
use std::path::Path;

fn bytes(st: &State, p: Value) -> Vec<u8> {
    match st.rpc("natscan", &p, &[]).unwrap() {
        Answer::Bytes(b) => b,
        Answer::Text(t) => panic!("text: {t}"),
    }
}

fn head(b: &[u8]) -> Value {
    let n = u32::from_le_bytes(b[..4].try_into().unwrap()) as usize;
    serde_json::from_slice(&b[4..4 + n]).unwrap()
}

fn put(st: &State, path: &Path) {
    let fid = st.pick(path.to_path_buf()).unwrap().0;
    let nat = json!({"key": "k", "c": 0, "id": 1, "centroid": false, "members": [{"name": "x.raw", "fid": fid}]});
    st.rpc("lr_put", &json!({"name": "x.raw", "nat": nat}), &[])
        .unwrap();
}

/// The same scans read by the engine alone, from another opening of the file.
fn expected(path: &Path) -> Vec<Vec<u8>> {
    let f = std::fs::File::open(path).unwrap();
    let fs = FileSet {
        members: vec![Member {
            name: "x.raw".into(),
            dim: f.metadata().unwrap().len(),
            data: Box::new(f),
            sha1: None,
        }],
    };
    let mut l = mzlab_lettori::open_sample(fs, &Limits::desktop(), Some(1)).unwrap();
    let n = l.index(0).unwrap().len();
    (0..n)
        .map(|k| mzlab_core::early_scan::bytes(&mut *l, 0, k).unwrap())
        .collect()
}

#[test]
fn a_scan_is_answered_before_the_index_and_after_it() {
    let dir = tempfile::tempdir().unwrap();
    let st = State::new();
    st.set_data_folder(dir.path().join("app"));
    st.set_index_folder(dir.path().join("idx")).unwrap();
    let path = dir.path().join("x.raw");
    std::fs::write(&path, thermo::Raw::tsq(63, 10).bytes()).unwrap();
    put(&st, &path);
    let want = expected(&path);
    assert!(want.len() > 3);
    // before any index
    for (k, w) in want.iter().enumerate() {
        assert_eq!(&bytes(&st, json!({"name": "x.raw", "k": k})), w, "scan {k}");
    }
    let first = bytes(&st, json!({"name": "x.raw"}));
    let rt_last = head(want.last().unwrap())["rt"].as_f64().unwrap();
    let at = bytes(&st, json!({"name": "x.raw", "rt": rt_last}));
    assert_eq!(
        head(&first)["k"],
        head(&bytes(&st, json!({"name": "x.raw", "rt": -1.0})))["k"]
    );
    assert_eq!(head(&at)["rt"].as_f64(), Some(rt_last));
    let outside = st.rpc("natscan", &json!({"name": "x.raw", "k": want.len()}), &[]);
    assert_eq!(outside.err().map(|e| e.key), Some("err.scan.outside"));
    let unknown = st.rpc("natscan", &json!({"name": "y.raw", "k": 0}), &[]);
    assert_eq!(
        unknown.err().map(|e| e.key),
        Some("err.session.fileNotFound")
    );
    // and with the index built
    st.rpc("lr_index", &json!({"name": "x.raw"}), &[]).unwrap();
    assert_eq!(&bytes(&st, json!({"name": "x.raw", "k": 2})), &want[2]);
    // the file written again under the same path: registered again, read anew
    std::fs::write(&path, thermo::Raw::tsq(63, 4).bytes()).unwrap();
    put(&st, &path);
    let again = expected(&path);
    assert_ne!(again.len(), want.len());
    assert_eq!(&bytes(&st, json!({"name": "x.raw", "k": 1})), &again[1]);
    assert_eq!(head(&again[1])["scans"].as_u64(), Some(again.len() as u64));
}

#[test]
fn the_products_of_a_survey_scan_are_asked_by_their_parent() {
    let dir = tempfile::tempdir().unwrap();
    let st = State::new();
    st.set_data_folder(dir.path().join("app"));
    st.set_index_folder(dir.path().join("idx")).unwrap();
    let path = dir.path().join("x.raw");
    let made = mzlab_rawsynth::set::files();
    let dda = made.iter().find(|f| f.name == "exploris_dda_v66.raw");
    std::fs::write(&path, &dda.unwrap().bytes).unwrap();
    put(&st, &path);
    let survey = head(&bytes(&st, json!({"name": "x.raw"})))["k"].clone();
    let first = bytes(&st, json!({"name": "x.raw", "parent": survey}));
    let h = head(&first);
    assert_eq!((&h["level"], &h["parent"]), (&json!(2), &survey));
    // the same product by its number; the survey itself and a missing row are nobody's product
    let k = h["k"].as_u64().unwrap();
    let ask = |k: u64| bytes(&st, json!({"name": "x.raw", "parent": survey, "k": k}));
    assert_eq!(ask(k), first);
    assert!(ask(survey.as_u64().unwrap()).is_empty());
    assert!(ask(h["scans"].as_u64().unwrap()).is_empty());
}
