//! Indexes kept between runs, samples of a maker's file (`kept_nat.rs`): after a cold start a `.raw`, a `.wiff` pair and a `.D` folder take their kept
//! index back when every member is unchanged and the sample and centroid choice match, with the `missing` and `cause` of a build; a changed member,
//! another sample or another centroid choice under the same name builds again.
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

fn rpc(st: &State, op: &str, p: Value) -> Value {
    match st.rpc(op, &p, &[]).unwrap() {
        Answer::Text(t) => serde_json::from_str(&t).unwrap(),
        Answer::Bytes(_) => panic!("bytes"),
    }
}

/// One dataset: the members as `(name, path)`.
struct Set(Vec<(String, PathBuf)>);

impl Set {
    /// Registers sample `id` (position `c`) of the dataset as `name` and indexes it: the answer of `lr_index`.
    fn index(&self, st: &State, name: &str, c: usize, id: u32, centroid: bool) -> Value {
        let members: Vec<Value> = self
            .0
            .iter()
            .map(|(n, p)| json!({"name": n, "fid": st.pick(p.clone()).unwrap().0}))
            .collect();
        let nat = json!({"key": "k", "c": c, "id": id, "centroid": centroid, "members": members});
        rpc(st, "lr_put", json!({"name": name, "nat": nat}));
        rpc(st, "lr_index", json!({"name": name}))
    }
}

fn kept_n(st: &State) -> u64 {
    rpc(st, "lr_kept", json!({}))["n"].as_u64().unwrap()
}

fn raw_set(dir: &Path) -> Set {
    std::fs::create_dir_all(dir).unwrap();
    let p = dir.join("x.raw");
    std::fs::write(&p, thermo::Raw::tsq(63, 10).bytes()).unwrap();
    Set(vec![("x.raw".into(), p)])
}

fn d_set(dir: &Path) -> Set {
    let d = dir.join("x.D/AcqData");
    std::fs::create_dir_all(&d).unwrap();
    let (idx, peak) = agilent_synth::encode(&agilent_synth::sample());
    std::fs::write(d.join("MSScan.bin"), idx).unwrap();
    std::fs::write(d.join("MSPeak.bin"), peak).unwrap();
    Set(["MSScan.bin", "MSPeak.bin"]
        .map(|n| (format!("x.D/AcqData/{n}"), d.join(n)))
        .to_vec())
}

/// The synthetic `.wiff` pair of the reference script; None when python3 cannot run it (a failure in CI).
fn wiff_set(dir: &Path) -> Option<Set> {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/wiff_riferimento.py");
    let ok = std::process::Command::new("python3")
        .arg(script)
        .arg(dir)
        .status()
        .is_ok_and(|s| s.success());
    if !ok && std::env::var_os("GITHUB_ACTIONS").is_some() {
        panic!("python3 tools/wiff_riferimento.py must run in CI");
    }
    let w = dir.join("prodotto.wiff");
    let scan = dir.join("prodotto.wiff.scan");
    ok.then(|| {
        Set(vec![
            ("prodotto.wiff".into(), w),
            ("prodotto.wiff.scan".into(), scan),
        ])
    })
}

/// The dataset indexed in a first run, then a cold start: what the second run gets for the same sample.
fn second_run(
    data: &Path,
    set: &Set,
    name: &str,
    ids: (usize, u32),
) -> (Value, Value, Vec<u8>, State) {
    let built = set.index(&state(data), name, ids.0, ids.1, false);
    assert!(built["kept"].is_null(), "the first opening builds: {built}");
    let index = data.join("idx").join(format!("{name}.mzidx"));
    let bytes = std::fs::read(&index).unwrap();
    let st = state(data);
    assert_eq!(
        rpc(&st, "lr_clear", json!({"keep": true})),
        json!({"kept": 1})
    );
    assert!(!index.exists(), "no index is left beside the session's");
    assert_eq!(kept_n(&st), 1);
    (built, Value::Null, bytes, st)
}

#[test]
fn a_kept_index_of_a_maker_sample_is_taken_back() {
    let dir = tempfile::tempdir().unwrap();
    let mut sets = vec![
        ("x.raw", raw_set(&dir.path().join("a")), (0, 0)),
        ("x.D", d_set(&dir.path().join("b")), (0, 0)),
    ];
    if let Some(w) = wiff_set(&dir.path().join("c")) {
        sets.push(("prodotto.wiff [2]", w, (1, 2)));
    }
    for (name, set, ids) in sets {
        let data = dir
            .path()
            .join(format!("run-{}", name.replace([' ', '[', ']'], "")));
        let (built, _, bytes, st) = second_run(&data, &set, name, ids);
        let again = set.index(&st, name, ids.0, ids.1, false);
        assert_eq!(again["kept"], true, "{name}: {again}");
        assert_eq!(
            (&again["missing"], &again["cause"]),
            (&built["missing"], &built["cause"]),
            "{name}"
        );
        let index = data.join("idx").join(format!("{name}.mzidx"));
        assert_eq!(
            std::fs::read(index).unwrap(),
            bytes,
            "{name}: the index of the first run"
        );
        assert_eq!(kept_n(&st), 0, "{name}: taken back, not copied");
    }
}

#[test]
fn a_changed_member_another_sample_or_another_centroid_choice_builds_again() {
    let dir = tempfile::tempdir().unwrap();
    // a member that changes (same name, other bytes)
    let raw = raw_set(&dir.path().join("a"));
    let data = dir.path().join("r1");
    let (_, _, _, st) = second_run(&data, &raw, "x.raw", (0, 0));
    std::fs::write(&raw.0[0].1, thermo::Raw::tsq(63, 12).bytes()).unwrap();
    let again = raw.index(&st, "x.raw", 0, 0, false);
    assert!(again["kept"].is_null(), "{again}");
    assert_eq!(kept_n(&st), 0, "the index of the old bytes is gone");

    // the centroid choice
    let data = dir.path().join("r2");
    let (_, _, _, st) = second_run(&data, &raw, "x.raw", (0, 0));
    assert!(raw.index(&st, "x.raw", 0, 0, true)["kept"].is_null());

    // a member of a `.D` that changes by one byte
    let d = d_set(&dir.path().join("b"));
    let data = dir.path().join("r3");
    let (_, _, _, st) = second_run(&data, &d, "x.D", (0, 0));
    let peak = &d.0[1].1;
    let mut b = std::fs::read(peak).unwrap();
    b.push(0);
    std::fs::write(peak, b).unwrap();
    assert!(d.index(&st, "x.D", 0, 0, false)["kept"].is_null());

    // another sample of the same wiff under the same name
    if let Some(w) = wiff_set(&dir.path().join("c")) {
        let data = dir.path().join("r4");
        let (_, _, _, st) = second_run(&data, &w, "prodotto.wiff", (0, 1));
        let other = w.index(&st, "prodotto.wiff", 1, 2, false);
        assert!(other["kept"].is_null(), "{other}");
    }
}

#[test]
fn a_note_of_another_engine_does_not_take_a_maker_sample_back() {
    let dir = tempfile::tempdir().unwrap();
    let raw = raw_set(dir.path());
    let (_, _, _, st) = second_run(&dir.path().join("r"), &raw, "x.raw", (0, 0));
    let note = dir.path().join("r/idx-kept/x.raw.keep");
    let old = std::fs::read_to_string(&note).unwrap();
    std::fs::write(&note, old.replacen('f', "f9", 1)).unwrap();
    assert!(raw.index(&st, "x.raw", 0, 0, false)["kept"].is_null());
}
