//! The provisional TIC of a native build (`early_then_open`): a `.raw` gives it from its scan head before its reader is opened, with the bits of the
//! index's TIC; a sample the head cannot serve gets it from the opened reader. Synthetic `.raw` of the readers tests (invented numbers).
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use super::{early_then_open, StopAt, PIECE};
use crate::idx_progress::Board;
use crate::natives::warm::WARM;
use crate::natives_tests::agilent_synth;
use mzlab_core::idxread::ReadAt;
use mzlab_core::readers::{tic_ms1, FileSet, Limits, Member};
use serde_json::Value;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

#[path = "../../mzlab-lettori/tests/common/thermo.rs"]
pub(crate) mod thermo;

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
    let members = [("w.raw".to_string(), path.to_path_buf())];
    let ready = (0..2000).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(10));
        WARM.ready(&members).is_some()
    });
    (st, ready)
}

/// The warm source is one for the whole process: the tests that look at it go one at a time.
static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn the_warm_source_is_the_one_the_route_opens() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("w.raw");
    std::fs::write(&path, thermo::Raw::tsq(63, 40).bytes()).unwrap();
    let members = vec![("w.raw".to_string(), path.clone())];

    // the guscio made during the build, against one made now from a reader opened now
    let (_st, ready) = indexed(&d.path().join("a"), &path);
    assert!(ready, "the build left no warm source");
    let (c, g, _) = WARM.take(&members, crate::shape::Shape::default()).unwrap();
    let mut l = crate::natives::open(&members, Default::default()).unwrap();
    assert_eq!(*g, mzlab_core::readers_mzml::guscio(&mut *l, c).unwrap());

    // the entry that takes the warm source, against the entry that opens the file again
    let (st, ready) = indexed(&d.path().join("b"), &path);
    assert!(ready);
    let warm = text(
        st.rpc("lr_entry", &serde_json::json!({"name": "w.raw"}), &[])
            .unwrap(),
    );
    assert!(
        WARM.ready(&members).is_none(),
        "lr_entry did not take the warm source"
    );
    let (st, ready) = indexed(&d.path().join("c"), &path);
    assert!(ready);
    assert!(WARM
        .take(&members, crate::shape::Shape::default())
        .is_some());
    let cold = text(
        st.rpc("lr_entry", &serde_json::json!({"name": "w.raw"}), &[])
            .unwrap(),
    );
    let v: Value = serde_json::from_str(&cold).unwrap();
    assert!(v.is_object());
    assert_eq!(v["source"], "w.raw"); // the file the user opened, for the integration table (`source` of manint.rs)
    assert_eq!(warm, cold);
}

/// The warm `guscio` counts in the same cap as one the route builds: older ones leave.
#[test]
fn a_warm_source_stays_inside_the_cap_of_the_shells() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("w.raw");
    std::fs::write(&path, thermo::Raw::tsq(63, 40).bytes()).unwrap();
    let (st, ready) = indexed(&d.path().join("a"), &path);
    assert!(ready, "the build left no warm source");
    let old = ("old".to_string(), 0);
    {
        let mut eng = st.eng.lock().unwrap();
        let full = Arc::new(vec![0; crate::natives::SHELLS]);
        eng.nat.shells.insert(old.clone(), full);
        eng.nat.order.push_back(old.clone());
    }
    st.rpc("lr_entry", &serde_json::json!({"name": "w.raw"}), &[])
        .unwrap();
    let eng = st.eng.lock().unwrap();
    assert!(!eng.nat.shells.contains_key(&old), "the older one stayed");
    assert_eq!(eng.nat.shells.len(), 1);
}

/// The reader kept for the entry is closed with its file: the file can be written again, on Windows too.
#[test]
fn a_file_that_leaves_the_list_is_closed() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("w.raw");
    let bytes = thermo::Raw::tsq(63, 40).bytes();
    std::fs::write(&path, &bytes).unwrap();
    let members = vec![("w.raw".to_string(), path.clone())];
    let (st, ready) = indexed(&d.path().join("a"), &path);
    assert!(ready);
    st.rpc("lr_remove", &serde_json::json!({"name": "w.raw"}), &[])
        .unwrap();
    assert_ne!(WARM.ready(&members), Some(true));
    std::fs::write(&path, &bytes).unwrap();
}

/// Bytes of a member that count the reads and raise the stop flag at read `at`, as «Cancel» does while a reader opens.
struct Raises {
    bytes: Vec<u8>,
    reads: Arc<AtomicUsize>,
    at: usize,
    stop: Arc<AtomicBool>,
}

impl ReadAt for Raises {
    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> Result<(), mzlab_core::Error> {
        if self.reads.fetch_add(1, Ordering::Relaxed) + 1 == self.at {
            self.stop.store(true, Ordering::Relaxed);
        }
        self.bytes.read_at(off, buf)
    }
}

fn raising(
    bytes: Vec<u8>,
    at: usize,
    reads: &Arc<AtomicUsize>,
    stop: &Arc<AtomicBool>,
) -> StopAt<Raises> {
    let inner = Raises {
        bytes,
        reads: reads.clone(),
        at,
        stop: stop.clone(),
    };
    StopAt {
        inner,
        stop: stop.clone(),
    }
}

#[test]
fn a_cancel_while_the_reader_opens_stops_it_at_its_next_read() {
    // an Agilent folder: its reader makes several reads, of more than one member, before it gives the index
    let open = |at: usize| {
        let (scan, peak) = agilent_synth::encode(&agilent_synth::sample());
        let (reads, stop) = (
            Arc::new(AtomicUsize::new(0)),
            Arc::new(AtomicBool::new(false)),
        );
        let members = [("MSScan.bin", scan), ("MSPeak.bin", peak)]
            .into_iter()
            .map(|(name, bytes)| Member {
                name: format!("s.D/AcqData/{name}"),
                dim: bytes.len() as u64,
                data: Box::new(raising(bytes, at, &reads, &stop)),
                sha1: None,
            })
            .collect();
        let r = mzlab_lettori::open_sample(FileSet { members }, &Limits::desktop(), None);
        (r.map(|_| ()), reads.load(Ordering::Relaxed))
    };
    let (whole, all) = open(usize::MAX);
    whole.unwrap();
    assert!(all > 2, "the open makes more than two reads");
    for at in 1..all {
        // whatever the reader makes of the failed read (it may leave an optional member out), the file is not touched again: `write` gives the cancel
        assert_eq!(open(at).1, at, "no read after the cancel");
    }
}

#[test]
fn a_read_of_a_whole_file_stops_between_two_pieces_and_gives_the_same_bytes() {
    let bytes: Vec<u8> = (0..PIECE * 2 + 5).map(|i| (i % 251) as u8).collect();
    let read = |at: usize| {
        let (reads, stop) = (
            Arc::new(AtomicUsize::new(0)),
            Arc::new(AtomicBool::new(false)),
        );
        let mut buf = vec![0u8; bytes.len() - 3];
        let r = raising(bytes.clone(), at, &reads, &stop).read_at(3, &mut buf);
        (r.map(|()| buf), reads.load(Ordering::Relaxed))
    };
    let (whole, reads) = read(usize::MAX);
    assert!(
        whole.unwrap() == bytes[3..],
        "the pieces join into the bytes asked"
    );
    assert_eq!(reads, 3);
    let (stopped, reads) = read(2);
    assert_eq!(stopped.unwrap_err().key, "err.load.cancelled");
    assert_eq!(reads, 2);
}

/// The pass before the decoding reads a whole `.raw`, and nothing of a file the cache would not hold, of another kind or that is not there.
#[test]
fn the_read_ahead_reads_a_raw_once_unless_it_is_too_big() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("s.RAW");
    let dim = crate::read_ahead::PIECE as u64 + 5;
    std::fs::File::create(&path).unwrap().set_len(dim).unwrap();
    let go = AtomicBool::new(false);
    let taken = |name: &str, at: &std::path::Path, most: u64| {
        let members = [(name.to_string(), at.to_path_buf())];
        crate::read_ahead::ahead(&members, most, &go)
            .unwrap()
            .is_some()
    };
    assert!(!taken("s.raw", &path, dim - 1));
    assert!(!taken("s.wiff", &path, dim));
    assert!(!taken("s.raw", &dir.path().join("gone.raw"), dim));
    assert!(taken("s.RAW", &path, dim));
    let mut file = std::fs::File::open(&path).unwrap();
    assert_eq!(crate::read_ahead::pass(&mut file, &go).unwrap(), dim);
    let stopped = crate::read_ahead::pass(&mut file, &AtomicBool::new(true));
    assert_eq!(stopped.unwrap_err().key, "err.load.cancelled");
}
