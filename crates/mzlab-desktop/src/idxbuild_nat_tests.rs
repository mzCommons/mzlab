//! The provisional TIC of a native build (`early_then_open`): a `.raw` gives it from its scan head before its reader is opened, with the bits of the
//! index's TIC; a sample the head cannot serve gets it from the opened reader. Synthetic `.raw` of the readers tests (invented numbers).
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use super::early_then_open;
use crate::idx_progress::Board;
use mzlab_core::readers::{tic_ms1, FileSet, Limits, Member};
use serde_json::Value;

#[path = "../../mzlab-lettori/tests/common/thermo.rs"]
mod thermo;

fn set(bytes: &[u8]) -> FileSet {
    FileSet {
        members: vec![Member {
            name: "s.raw".into(),
            dim: bytes.len() as u64,
            data: Box::new(bytes.to_vec()),
            sha1: None,
        }],
    }
}

/// The `tic` member of the board for `s.raw`, as the page reads it.
fn board_tic(b: &Board) -> Option<(Vec<f64>, Vec<f64>)> {
    let j: Value = serde_json::from_str(&b.json("s.raw")).unwrap();
    let list = |k: &str| -> Vec<f64> {
        j["tic"][k]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect()
    };
    j.get("tic").map(|_| (list("rt"), list("tic")))
}

#[test]
fn a_raw_shows_its_tic_from_the_head_before_its_reader_opens() {
    let bytes = thermo::Raw::tsq(63, 40).bytes();
    let b = Board::default();
    let e = b.begin("s.raw");
    let mut before = None;
    let mut l = early_then_open(&e.p, 0, set(&bytes), || {
        before = board_tic(&b);
        mzlab_lettori::open_sample(set(&bytes), &Limits::desktop(), None)
    })
    .unwrap();
    let (rt, tic) = tic_ms1(l.index(0).unwrap());
    let shown = before.expect("the TIC is on the board before the reader opens");
    let bits = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
    assert_eq!((bits(&shown.0), bits(&shown.1)), (bits(&rt), bits(&tic)));
}

#[test]
fn a_sample_the_head_cannot_serve_takes_the_tic_of_its_index() {
    let bytes = thermo::Raw::tsq(63, 40).bytes();
    let b = Board::default();
    let e = b.begin("s.raw");
    let mut before = Some((Vec::new(), Vec::new()));
    // sample 1 of the set: the head is read for sample 0 only, so the TIC comes after the reader opens
    let opened = early_then_open(&e.p, 1, set(&bytes), || {
        before = board_tic(&b);
        mzlab_lettori::open_sample(set(&bytes), &Limits::desktop(), None)
    });
    assert_eq!(before, None, "nothing shown before the reader");
    assert!(
        opened.is_err(),
        "a .raw has one sample: its index refuses sample 1"
    );
}

fn text(a: crate::rpc::Answer) -> String {
    match a {
        crate::rpc::Answer::Text(t) => t,
        crate::rpc::Answer::Bytes(b) => panic!("{} bytes", b.len()),
    }
}

/// The source made ready during the build (`natives_warm.rs`) is the one the route would open: the same `guscio` bytes, and the same `lr_entry`
/// whether the entry takes it or opens the file again.
///
/// A state with the `.raw` at `path` registered as a native sample and indexed; true when its warm source was ready within 20 s.
fn indexed(dir: &std::path::Path, path: &std::path::Path) -> (crate::State, bool) {
    let st = crate::State::new();
    st.set_data_folder(dir.join("app"));
    st.set_index_folder(dir.join("idx")).unwrap();
    let fid = st.pick(path.to_path_buf()).unwrap().0;
    let members = serde_json::json!([{"name": "w.raw", "fid": fid}]);
    let nat =
        serde_json::json!({"key": "k", "c": 0, "id": 0, "centroid": false, "members": members});
    st.rpc(
        "lr_put",
        &serde_json::json!({"name": "w.raw", "nat": nat}),
        &[],
    )
    .unwrap();
    st.rpc("lr_index", &serde_json::json!({"name": "w.raw"}), &[])
        .unwrap();
    let ready = (0..2000).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(10));
        crate::natives::warm::ready()
    });
    (st, ready)
}

#[test]
fn the_warm_source_is_the_one_the_route_opens() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("w.raw");
    std::fs::write(&path, thermo::Raw::tsq(63, 40).bytes()).unwrap();
    let members = vec![("w.raw".to_string(), path.clone())];

    // the guscio made during the build, against one made now from a reader opened now
    let (_st, ready) = indexed(&d.path().join("a"), &path);
    assert!(ready, "the build left no warm source");
    let (c, g) = crate::natives::warm::take(&members, false).unwrap();
    let mut l = crate::natives::open(&members, false).unwrap();
    assert_eq!(*g, mzlab_core::readers_mzml::guscio(&mut *l, c).unwrap());

    // the entry that takes the warm source, against the entry that opens the file again
    let (st, ready) = indexed(&d.path().join("b"), &path);
    assert!(ready);
    let warm = text(
        st.rpc("lr_entry", &serde_json::json!({"name": "w.raw"}), &[])
            .unwrap(),
    );
    assert!(
        !crate::natives::warm::ready(),
        "lr_entry did not take the warm source"
    );
    let (st, ready) = indexed(&d.path().join("c"), &path);
    assert!(ready);
    assert!(crate::natives::warm::take(&members, false).is_some());
    let cold = text(
        st.rpc("lr_entry", &serde_json::json!({"name": "w.raw"}), &[])
            .unwrap(),
    );
    let v: Value = serde_json::from_str(&cold).unwrap();
    assert!(v.is_object());
    assert_eq!(v["source"], "w.raw"); // the file the user opened, for the integration table (`source` of manint.rs)
    assert_eq!(warm, cold);
}
