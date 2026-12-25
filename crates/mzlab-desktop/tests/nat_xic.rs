//! `natxic` in the app (`nat_xic.rs`): the XIC of a sample of a maker's file read from its scans before its index exists is, byte for byte, what
//! `idxxicbin` answers once the index is built, also when several windows are asked in one pass; a file that is not a maker's sample, or one
//! whose index is built, answers no bytes.
#[path = "shared/app_state.rs"]
mod app_state;

#[path = "../../mzlab-core/tests/agilent_synth/mod.rs"]
mod agilent_synth;
#[path = "../../mzlab-lettori/tests/common/thermo.rs"]
mod thermo;

use app_state::state;
use mzlab_desktop::rpc::Answer;
use mzlab_desktop::State;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn bytes(st: &State, op: &str, p: Value) -> Vec<u8> {
    match st.rpc(op, &p, &[]).unwrap() {
        Answer::Bytes(b) => b,
        Answer::Text(t) => panic!("{op}: text {t:.200}"),
    }
}

fn doubles(b: &[u8]) -> Vec<f64> {
    b.chunks_exact(8)
        .map(|c| f64::from_le_bytes(c.try_into().unwrap()))
        .collect()
}

/// The whole trace of the question, asked again until it is done: every answer on the way is a prefix of the last.
fn from_scans(st: &State, ask: &Value) -> Vec<u8> {
    let mut before: Vec<f64> = Vec::new();
    for _ in 0..2000 {
        let b = bytes(st, "natxic", ask.clone());
        let v = doubles(&b);
        let n = v[3] as usize;
        assert_eq!(v.len(), 4 + 2 * n);
        let (rt, old) = (&v[4..4 + n], before.len() / 2);
        assert!(old <= n);
        assert_eq!(&before[..old], &rt[..old], "the times read before stay");
        assert_eq!(
            &before[old..],
            &v[4 + n..4 + n + old],
            "the sums read before stay"
        );
        before = [rt, &v[4 + n..]].concat();
        if v[0] == 1.0 {
            assert_eq!(v[1], v[2], "done means every scan");
            return b[32..].to_vec();
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    panic!("natxic never finished");
}

/// The whole traces of a question with several windows (one pass over the scans): per window the bytes of `rt` and `y`, as `from_scans` gives
/// for that window alone.
fn many_from_scans(st: &State, ask: &Value, windows: usize) -> Vec<Vec<u8>> {
    for _ in 0..2000 {
        let v = doubles(&bytes(st, "natxic", ask.clone()));
        if v[0] == 1.0 {
            let mut out = Vec::new();
            let mut i = 3;
            for _ in 0..windows {
                let n = v[i] as usize;
                out.push(
                    v[i + 1..i + 1 + 2 * n]
                        .iter()
                        .flat_map(|x| x.to_le_bytes())
                        .collect(),
                );
                i += 1 + 2 * n;
            }
            assert_eq!(i, v.len(), "nothing after the last window");
            return out;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    panic!("natxic never finished");
}

fn check(dir: &Path, members: Vec<(String, PathBuf)>, windows: &[(f64, f64)]) {
    let st = state(dir);
    let list: Vec<Value> = members
        .iter()
        .map(|(n, p)| json!({"name": n, "fid": st.pick(p.clone()).unwrap().0}))
        .collect();
    let nat = json!({"key": "k", "c": 0, "id": 1, "centroid": false, "members": list});
    st.rpc("lr_put", &json!({"name": "x.mzML", "nat": nat}), &[])
        .unwrap();
    let mut early = Vec::new();
    for level in [1u8, 2] {
        for &(mz, tol) in windows {
            let ask = json!({"name": "x.mzML", "mz": mz, "tol": tol, "level": level});
            early.push((level, mz, tol, from_scans(&st, &ask)));
        }
        // the same windows asked ten at a time: each trace is the one of its window asked alone
        for group in windows.chunks(10) {
            let list: Vec<Value> = group.iter().map(|&(m, t)| json!([m, t])).collect();
            let ask = json!({"name": "x.mzML", "windows": list, "level": level});
            for (&(mz, tol), got) in group.iter().zip(many_from_scans(&st, &ask, group.len())) {
                let alone = early
                    .iter()
                    .find(|e| e.0 == level && e.1 == mz && e.2 == tol);
                assert_eq!(
                    Some(&got),
                    alone.map(|e| &e.3),
                    "level {level}, {mz} +- {tol} among others"
                );
            }
        }
    }
    st.rpc("lr_index", &json!({"name": "x.mzML"}), &[]).unwrap();
    // with the index in place the scans are no longer read: the page asks the index
    assert!(bytes(
        &st,
        "natxic",
        json!({"name": "x.mzML", "mz": 100.0, "tol": 0.5, "level": 1})
    )
    .is_empty());
    st.rpc("idxopen", &json!({"slot": 0, "name": "x.mzML"}), &[])
        .unwrap();
    let mut points = 0;
    for (level, mz, tol, got) in early {
        let want = bytes(
            &st,
            "idxxicbin",
            json!({"slot": 0, "level": level, "mz": mz, "tol": tol}),
        );
        assert_eq!(got, want, "level {level}, {mz} +- {tol}");
        points += want.len() / 16;
    }
    assert!(points > 0, "no scan compared");
}

#[test]
fn the_trace_before_the_index_is_the_trace_of_the_index() {
    let dir = tempfile::tempdir().unwrap();
    let raw = dir.path().join("x.raw");
    std::fs::write(&raw, thermo::Raw::tsq(63, 40).bytes()).unwrap();
    let windows: Vec<(f64, f64)> = (0..30)
        .map(|k| (40.0 + f64::from(k) * 23.7, [0.3, 5.0, 60.0][k as usize % 3]))
        .collect();
    check(
        &dir.path().join("raw"),
        vec![("x.raw".into(), raw)],
        &windows,
    );

    let d = dir.path().join("x.D/AcqData");
    std::fs::create_dir_all(&d).unwrap();
    let (idx, peak) = agilent_synth::encode(&agilent_synth::sample());
    std::fs::write(d.join("MSScan.bin"), idx).unwrap();
    std::fs::write(d.join("MSPeak.bin"), peak).unwrap();
    let members = ["MSScan.bin", "MSPeak.bin"]
        .map(|n| (format!("x.D/AcqData/{n}"), d.join(n)))
        .to_vec();
    check(&dir.path().join("d"), members, &windows);
}

#[test]
fn a_file_that_is_not_a_makers_sample_answers_no_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let st = state(dir.path());
    assert!(bytes(
        &st,
        "natxic",
        json!({"name": "absent.mzML", "mz": 100.0, "tol": 0.5, "level": 1})
    )
    .is_empty());
    assert!(st
        .rpc("natxic", &json!({"name": "absent.mzML", "tol": 0.5}), &[])
        .is_err());
    // windows: each a pair of numbers, at least one and at most ten
    for bad in [
        json!([]),
        json!([[100.0]]),
        json!([[100.0, "x"]]),
        json!(vec![[100.0, 0.5]; 11]),
    ] {
        let p = json!({"name": "absent.mzML", "windows": bad, "level": 1});
        assert!(st.rpc("natxic", &p, &[]).is_err(), "{p}");
    }
}
