//! The progress board of the index builds: what `idxprogress` answers while a build reads its source, and after it.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use super::*;
use serde_json::Value;
use std::io::Cursor;

fn at(b: &Board, name: &str) -> Value {
    serde_json::from_str(&b.json(name)).unwrap()
}

#[test]
fn a_source_read_in_pieces_reports_its_farthest_byte_and_never_goes_back() {
    let b = Board::default();
    let e = b.begin("a.mzML");
    e.p.sized(1000);
    let mut src = Tally::new(Cursor::new(vec![7u8; 1000]), &e.p, READ, 1000);
    let mut buf = [0u8; 300];
    let mut seen = Vec::new();
    for _ in 0..2 {
        src.read_exact(&mut buf).unwrap();
        seen.push(at(&b, "a.mzML")["done"].as_u64().unwrap());
    }
    src.seek(SeekFrom::Start(100)).unwrap();
    src.read_exact(&mut buf).unwrap();
    seen.push(at(&b, "a.mzML")["done"].as_u64().unwrap());
    assert_eq!(seen, vec![300, 600, 600]);
    let j = at(&b, "a.mzML");
    assert_eq!(
        (j["phase"].as_str(), j["total"].as_u64(), j["size"].as_u64()),
        (Some("read"), Some(1000), Some(1000))
    );
}

#[test]
fn the_provisional_tic_is_handed_out_once_and_a_single_point_is_not_a_chart() {
    let b = Board::default();
    let e = b.begin("s.raw");
    e.p.early(&[0.5], &[10.0]);
    assert!(at(&b, "s.raw").get("tic").is_none());
    e.p.early(&[0.5, 1.0], &[10.0, 20.5]);
    e.p.set(SCANS, 3, 8);
    let first = at(&b, "s.raw");
    assert_eq!(first["tic"]["rt"], serde_json::json!([0.5, 1.0]));
    assert_eq!(first["tic"]["tic"], serde_json::json!([10.0, 20.5]));
    assert_eq!(
        (
            first["phase"].as_str(),
            first["done"].as_u64(),
            first["total"].as_u64()
        ),
        (Some("scans"), Some(3), Some(8))
    );
    assert!(at(&b, "s.raw").get("tic").is_none());
}

#[test]
fn a_build_that_ended_leaves_the_board_and_a_newer_one_of_the_name_stays() {
    let b = Board::default();
    let old = b.begin("a.mzML");
    let new = b.begin("a.mzML");
    new.p.set(SCAN, 1, 2);
    drop(old);
    assert_eq!(at(&b, "a.mzML")["phase"], "scan");
    drop(new);
    assert_eq!(b.json("a.mzML"), "{}");
    assert_eq!(b.json("never.mzML"), "{}");
}

/// A real build of an mzML: its entry is on the board from the start to the end, with the TIC of the scan table and, at the end, every byte read.
#[test]
fn the_build_of_an_mzml_tells_its_tic_and_ends_with_every_byte_read() {
    let ex = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../mzlab/web/esempi/FullScan-10min.mzML");
    let size = std::fs::metadata(&ex).unwrap().len();
    let d = tempfile::tempdir().unwrap();
    let b = crate::idxbuild::IdxBuilder::with_threads(d.path().to_path_buf(), 1).unwrap();
    let name = "FullScan-10min.mzML";
    let over = std::sync::atomic::AtomicBool::new(false);
    let held = std::thread::scope(|s| {
        // the entry lives as long as the build: a watcher that never sleeps finds it
        let watch = s.spawn(|| loop {
            let p = b.board.0.lock().unwrap().get(name).cloned();
            if p.is_some() || over.load(Ordering::Relaxed) {
                return p;
            }
            std::thread::yield_now();
        });
        b.build(&ex, name, None).unwrap();
        over.store(true, Ordering::Relaxed);
        watch.join().unwrap()
    });
    assert_eq!(b.progress(name), "{}", "the entry goes with the build");
    let j: Value = serde_json::from_str(&held.expect("seen while it ran").json()).unwrap();
    assert_eq!(j["phase"], "read");
    assert_eq!(
        (j["done"].as_u64(), j["total"].as_u64(), j["size"].as_u64()),
        (Some(size), Some(size), Some(size))
    );
    let (rt, tic) = (
        j["tic"]["rt"].as_array().unwrap(),
        j["tic"]["tic"].as_array().unwrap(),
    );
    assert!(
        rt.len() > 10 && rt.len() == tic.len(),
        "{} {}",
        rt.len(),
        tic.len()
    );
    assert!(rt.windows(2).all(|w| w[0].as_f64() < w[1].as_f64()));
}

#[test]
fn the_rounds_count_what_they_read_back_once() {
    let b = Board::default();
    let e = b.begin("a.mzML");
    let mut sp = Rounds::new(Cursor::new(Vec::new()), &e.p);
    for k in 0..4u64 {
        sp.put(k * 10, &[k as u8; 10]).unwrap();
    }
    let mut buf = [0u8; 10];
    let mut seen = Vec::new();
    // the second partition is dense: two rounds read it
    for off in [0, 10, 10, 20, 30] {
        sp.get(off, &mut buf).unwrap();
        seen.push(at(&b, "a.mzML")["done"].as_u64().unwrap());
    }
    assert_eq!((seen, buf), (vec![10, 20, 20, 30, 40], [3; 10]));
    let j = at(&b, "a.mzML");
    assert_eq!(
        (j["phase"].as_str(), j["total"].as_u64()),
        (Some("index"), Some(40))
    );
}
