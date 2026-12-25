//! The route `feat/grafo` with `kind: "parentms2"` (the reference MS2 of the Flow parent card, the file sent as base64 as for `open/1`) gives the
//! `parentms2/1` bytes of `mzlab_core::parentms2::check`, the function of `mzlab-cli mol parent-ms2` and of the engine `.wasm` (`tests/test_parent_ms2_wasm.py`),
//! and keeps the key of a scan the file does not hold. A file of the disk given by number (`fid`, as the system dialog registers it) gives the same bytes,
//! read from the disk in blocks as `mzlab-cli mol parent-ms2` reads it.

#[path = "shared/b64.rs"]
mod b64;

use b64::b64;
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};
use mzlab_desktop::rpc::Answer;
use mzlab_desktop::State;
use serde_json::json;

/// Two product-ion scans (`scan=7`, `scan=8`) of a generic precursor.
fn synthetic_ms2() -> Vec<u8> {
    let mut w = MzmlWriter::new(
        Vec::new(),
        &Header {
            run: "ref".into(),
            ..Default::default()
        },
    )
    .unwrap();
    w.open_spectra(2).unwrap();
    for i in 0..2usize {
        w.spectrum(&Spectrum {
            index: i,
            id: format!("controllerType=0 controllerNumber=1 scan={}", 7 + i),
            level: 2,
            rt: 2.5 + 0.02 * i as f64,
            polarity: 1,
            precursor: Some(180.1),
            mz: vec![77.04, 105.03, 133.06 + i as f64, 162.09],
            intensity: vec![300.0, 1200.0, 800.0, 50.0],
            ..Default::default()
        })
        .unwrap();
    }
    w.close_spectra().unwrap();
    w.finish().unwrap()
}

#[test]
fn parentms2_route_gives_the_bytes_of_the_function() {
    let st = State::new();
    let bytes = synthetic_ms2();
    let sha = mzlab_core::budget::sha256_hex(&bytes);
    for (scan, card) in [(8, None), (7, Some(sha.as_str())), (8, Some("00"))] {
        let want = mzlab_core::parentms2::check(&bytes[..], "ref.mzML", scan, card).unwrap();
        let mut req = json!({"data": b64(&bytes), "file": "ref.mzML", "scan": scan});
        if let Some(c) = card {
            req["card_sha256"] = json!(c);
        }
        match st
            .rpc(
                "feat/grafo",
                &json!({"kind": "parentms2", "request": req}),
                &[],
            )
            .unwrap()
        {
            Answer::Text(t) => assert_eq!(t, want),
            Answer::Bytes(_) => panic!("bytes"),
        }
    }
    let bad = st.rpc("feat/grafo", &json!({"kind": "parentms2", "request": {"data": b64(&bytes), "file": "ref.mzML", "scan": 3}}), &[]);
    assert_eq!(bad.err().map(|e| e.key), Some("err.parent.scan"));
    let bad = st.rpc(
        "feat/grafo",
        &json!({"kind": "parentms2", "request": {"data": "%%", "file": "ref.mzML", "scan": 7}}),
        &[],
    );
    assert_eq!(bad.err().map(|e| e.key), Some("err.parent.ms2"));
}

#[test]
fn parentms2_route_reads_a_file_of_the_disk_by_number() {
    let st = State::new();
    let bytes = synthetic_ms2();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ref.mzML");
    std::fs::write(&path, &bytes).unwrap();
    let (fid, _) = st.pick(path).unwrap();
    let sha = mzlab_core::budget::sha256_hex(&bytes);
    let ask = |req: serde_json::Value| {
        st.rpc(
            "feat/grafo",
            &json!({"kind": "parentms2", "request": req}),
            &[],
        )
    };
    for (scan, card) in [(8, None), (7, Some(sha.as_str()))] {
        let want = mzlab_core::parentms2::check(&bytes[..], "ref.mzML", scan, card).unwrap();
        let mut req = json!({"fid": fid, "file": "ref.mzML", "scan": scan});
        if let Some(c) = card {
            req["card_sha256"] = json!(c);
        }
        match ask(req).unwrap() {
            Answer::Text(t) => assert_eq!(t, want),
            Answer::Bytes(_) => panic!("bytes"),
        }
    }
    let bad = ask(json!({"fid": fid, "file": "ref.mzML", "scan": 3}));
    assert_eq!(bad.err().map(|e| e.key), Some("err.parent.scan"));
    let bad = ask(json!({"fid": fid + 99, "file": "ref.mzML", "scan": 7}));
    assert_eq!(bad.err().map(|e| e.key), Some("err.file.unknown"));
    let bad = ask(json!({"fid": fid, "file": "ref.mzML", "scan": 7.5}));
    assert_eq!(bad.err().map(|e| e.key), Some("err.parent.ms2"));
}
