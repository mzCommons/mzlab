//! mzFinder in the app: the routes `feat/*` on the high-resolution examples give the same bytes and the same JSON as the steps of the `.wasm`
//! (`mzlab_ops::run::feat::run`, `mzlab_feat::legacy`) run directly on the same `.mzidx`: the `.mzfeatf`, the `.mzfeat`, the one with the proofs.
use std::fs::File;
use std::path::Path;

use mzlab_core::budget::MemBudget;
use mzlab_core::idxread::Index;
use mzlab_desktop::rpc::Answer;
use mzlab_desktop::State;
use mzlab_feat::legacy;
use mzlab_feat::store::Slice;
use mzlab_ops::run::feat::run;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

const NAMES: [&str; 2] = ["HRMS-0min.mzML", "HRMS-10min.mzML"];
const PARENT: &str = "C13H24N4O3S";

fn text(a: Answer) -> String {
    match a {
        Answer::Text(t) => t,
        Answer::Bytes(_) => panic!("bytes"),
    }
}

fn sha(b: &[u8]) -> String {
    Sha256::digest(b)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect::<String>()
}

fn open(path: &Path) -> Index<File> {
    let f = File::open(path).unwrap();
    let size = f.metadata().unwrap().len();
    Index::open(f, size).unwrap()
}

struct Env {
    st: State,
    root: std::path::PathBuf,
    paths: Vec<std::path::PathBuf>,
    _data: tempfile::TempDir,
}

impl Env {
    fn r(&self, op: &str, p: Value) -> String {
        text(self.st.rpc(op, &p, &[]).unwrap())
    }
    fn json(&self, op: &str, p: Value) -> Value {
        serde_json::from_str(&self.r(op, p)).unwrap()
    }
}

/// The four examples registered and indexed by the routes of the page's list.
fn setup() -> Env {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let data = tempfile::tempdir().unwrap();
    let st = State::new();
    st.set_data_folder(data.path().join("app"));
    st.set_index_folder(data.path().join("idx")).unwrap();
    for n in NAMES {
        let (id, _) = st.pick(root.join("mzlab/web/esempi").join(n)).unwrap();
        st.rpc("lr_put", &json!({"name": n, "fid": id}), &[])
            .unwrap();
        st.rpc("lr_index", &json!({"name": n}), &[]).unwrap();
    }
    let paths = NAMES
        .iter()
        .map(|n| st.indexer().unwrap().path(n).unwrap())
        .collect();
    Env {
        st,
        root,
        paths,
        _data: data,
    }
}

fn budget() -> MemBudget {
    MemBudget::mb(mzlab_core::budget::NATIVE_BUDGET_MB as f64)
}

/// L1-L3, L4-L6: the `.mzfeatf` of every file and the table, as the direct steps write them.
fn detect_and_align(e: &Env) -> (Vec<Vec<u8>>, Vec<u8>) {
    let rec = run::recipe_for("", &mut open(&e.paths[0])).unwrap();
    let mut stored = Vec::new();
    for (n, p) in NAMES.iter().zip(&e.paths) {
        let direct = run::detect(&mut open(p), n, &rec).unwrap();
        assert_eq!(
            e.json("feat/detect", json!({"name": n, "recipe": ""}))["sha256"],
            sha(&direct),
            "{n}"
        );
        stored.push(direct);
    }
    let mut table = Vec::new();
    run::align_to(
        &mut stored.clone(),
        &budget(),
        &rec,
        |k| Ok(open(&e.paths[k])),
        &mut table,
    )
    .unwrap();
    assert_eq!(
        e.json("feat/align", json!({"names": NAMES, "recipe": ""}))["sha256"],
        sha(&table)
    );
    // the progress the page asks for ends where the one of the `.wasm` ends (`align_series_to`, the same steps at most once per 1 %)
    let mut last = (0, 0);
    let mut seen = |d, t| last = (d, t);
    let mut pace = mzlab_core::pace::Pace::new(&mut seen);
    let mut again = Vec::new();
    let open_k = |k: usize| Ok(open(&e.paths[k]));
    run::align_to_spilling(
        &mut stored.clone(),
        &budget(),
        &rec,
        None,
        open_k,
        &mut again,
        None,
        None,
        &mut |d, t| pace.at(d, t),
    )
    .unwrap();
    assert!(again == table && last.1 > 0 && last.0 == last.1, "{last:?}");
    let step: serde_json::Value = serde_json::from_str(&mzlab_feat::legacy::progress::json(
        "hr",
        "align",
        last.0 as u32,
        last.1 as u32,
    ))
    .unwrap();
    assert_eq!(e.json("feat/progress", json!({})), step);
    (stored, table)
}

/// L7-L9: the hypotheses and the table with the proofs; returns the table with `evid`.
fn hypotheses_and_proofs(e: &Env, stored: Vec<Vec<u8>>, table: &[u8]) -> Vec<u8> {
    let rec = run::recipe_from_json("").unwrap();
    let rules = std::fs::read_to_string(e.root.join("TP_Mine/data/regole_tp_3.json")).unwrap();
    let hy = e.json(
        "feat/hypotheses",
        json!({"names": NAMES, "rules": rules, "structure": "", "parent": PARENT, "recipe": ""}),
    );
    let mut ix: Vec<_> = e.paths.iter().map(|p| open(p)).collect();
    let h = run::hypotheses_stored(
        &mut ix,
        &mut stored.clone(),
        rules.as_bytes(),
        "",
        PARENT,
        None,
        &rec,
    )
    .unwrap();
    assert_eq!(
        (hy["tried"].as_u64(), hy["found"].as_u64()),
        (Some(h.result.tried.into()), Some(h.result.found.into()))
    );
    let minutes: Vec<f64> = NAMES
        .iter()
        .map(|n| legacy::sample::guess(n).time.unwrap_or(f64::NAN))
        .collect();
    let ev = e.json("feat/evidence", json!({"minutes": minutes, "recipe": ""}));
    let mut out = Vec::new();
    run::evidence_to(
        &mut Slice(table),
        table.len() as u64,
        &h,
        &minutes,
        None,
        &rec,
        &budget(),
        &mut out,
    )
    .unwrap();
    assert_eq!(ev["sha256"], sha(&out));
    out
}

/// The views of the table with the proofs, which the app keeps.
fn views(e: &Env, proofs: &[u8]) {
    let piece =
        e.st.rpc(
            "feat/table",
            &json!({"kind": "bytes", "off": 0, "len": 8}),
            &[],
        )
        .unwrap();
    assert!(matches!(piece, Answer::Bytes(b) if b == proofs[..8]));
    let list: Vec<Value> = NAMES
        .iter()
        .map(|n| json!({"name": n, "sha256": ""}))
        .collect();
    let samples = e.r(
        "feat/table",
        json!({"kind": "samples", "files": json!({"files": list}).to_string()}),
    );
    assert!(samples.contains("HRMS-0min"), "{samples}");
    assert!(e
        .r(
            "feat/table",
            json!({"kind": "view", "samples": samples, "spec": ""})
        )
        .contains("\"rows\""));
    let tp = e.r(
        "feat/table",
        json!({"kind": "tp_table", "samples": samples, "spec": "[0]"}),
    );
    assert!(tp.contains("tptab/1"), "{tp}");
    let asked = "{\"control\":1}";
    let quality = e.r(
        "feat/table",
        json!({"kind": "series_qc", "samples": samples, "spec": "", "options": asked}),
    );
    let size = proofs.len() as u64;
    let made = mzlab_ops::run::table::core::series_qc_json(
        &mut mzlab_feat::store::Slice(proofs),
        size,
        &samples,
        "",
        asked,
    );
    assert_eq!(quality, made.unwrap());
    let asked = "{\"ids\":[1]}";
    let evidence = e.r(
        "feat/table",
        json!({"kind": "row_evidence", "samples": samples, "options": asked}),
    );
    let made = mzlab_ops::run::table::core::row_evidence_json(
        &mut mzlab_feat::store::Slice(proofs),
        size,
        &samples,
        asked,
    );
    assert_eq!(evidence, made.unwrap());
    assert!(e.st.rpc("feat/nope", &json!({}), &[]).is_err());
}

#[test]
fn routes_give_the_bytes_and_the_json_of_the_steps() {
    let e = setup();
    let (stored, table) = detect_and_align(&e);
    let proofs = hypotheses_and_proofs(&e, stored, &table);
    views(&e, &proofs);
}

#[test]
fn detect_of_several_files_at_once_gives_the_same_bytes() {
    let e = setup();
    let rec = run::recipe_for("", &mut open(&e.paths[0])).unwrap();
    let direct: Vec<String> = NAMES
        .iter()
        .zip(&e.paths)
        .map(|(n, p)| sha(&run::detect(&mut open(p), n, &rec).unwrap()))
        .collect();
    let together: Vec<String> = std::thread::scope(|s| {
        let hs: Vec<_> = NAMES
            .iter()
            .map(|n| {
                let e = &e;
                s.spawn(move || {
                    e.json("feat/detect", json!({"name": n, "recipe": ""}))["sha256"]
                        .as_str()
                        .unwrap()
                        .to_string()
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    assert_eq!(together, direct);
}

#[test]
fn preview_and_version_routes_equal_the_wasm_functions() {
    let e = setup();
    assert_eq!(
        e.r("feat/version", json!({})),
        format!("\"{}\"", mzlab_feat::CRATE_VERSION)
    );
    for recipe in ["", r#"{"floor":1234.5}"#] {
        let mut ix = open(&e.paths[0]);
        let r = run::recipe_for(recipe, &mut ix).unwrap();
        let direct = run::preview(&mut ix, &r, run::floor_given(recipe)).unwrap();
        assert_eq!(
            e.r("feat/preview", json!({"name": NAMES[0], "recipe": recipe})),
            direct,
            "recipe {recipe:?}"
        );
    }
}

#[test]
fn estimate_route_equals_estimate_of_on_the_same_index() {
    use mzlab_ops::run::feat::run_estimate::estimate_of;
    let e = setup();
    for params in ["{}", r#"{"hint_between":0.9}"#] {
        let mut ix = open(&e.paths[0]);
        let given = mzlab_feat::flow_ms2::json_params(params).unwrap();
        let (direct, _) = estimate_of(&mut ix, NAMES[0], &given).unwrap();
        assert_eq!(
            e.r("feat/estimate", json!({"name": NAMES[0], "params": params})),
            direct,
            "params {params}"
        );
    }
}

#[test]
fn files_route_lists_the_indexed_files() {
    let e = setup();
    let mut want: Vec<&str> = NAMES.to_vec();
    want.sort();
    assert_eq!(e.json("feat/files", json!({})), json!(want));
}

#[test]
fn polpair_route_pairs_the_held_run_with_the_kept_one_and_holds_the_kept_one_again() {
    let e = setup();
    let (_, table) = detect_and_align(&e);
    // nothing kept: the state error, and the held table stays
    assert!(e
        .st
        .rpc("feat/polpair", &json!({"step": "pair", "pol": 1}), &[])
        .is_err());
    e.r("feat/polpair", json!({"step": "stash"}));
    // the run of the "other polarity" replaces the held table (here the same files: the pairing finds no pair)
    e.json("feat/align", json!({"names": NAMES, "recipe": ""}));
    let pairs = e.json("feat/polpair", json!({"step": "pair", "pol": 1}));
    assert_eq!(pairs["schema"], "polpair/1");
    let held = text(
        e.st.rpc(
            "feat/table",
            &json!({"kind": "bytes", "off": 0, "len": table.len()}),
            &[],
        )
        .map(|a| match a {
            Answer::Bytes(b) => Answer::Text(sha(&b)),
            t => t,
        })
        .unwrap(),
    );
    assert_eq!(held, sha(&table));
}

/// `feat/table` `card` with a `feature-decisions/1` that carries the structure the user accepted (CARD-ACCEPTED-STRUCTURE): the app draws it natively
/// and writes the page of `mzlab-cli table card --decisions` (`card_html` on `card_draw::drawn`), which tests/test_feat_slots_wasm.py compares with the
/// site's `.wasm`; the level is not written by it, and a document without it gives the page of before.
#[test]
fn card_route_draws_the_accepted_structure_as_the_cli_does() {
    use mzlab_ops::run::table::core as t;
    let e = setup();
    let (_, table) = detect_and_align(&e);
    let (size, digest) = (table.len() as u64, sha(&table));
    let list: Vec<Value> = NAMES
        .iter()
        .map(|n| json!({"name": n, "sha256": ""}))
        .collect();
    let samples = e.r(
        "feat/table",
        json!({"kind": "samples", "files": json!({"files": list}).to_string()}),
    );
    let samples = samples.as_str();
    let view = e.json(
        "feat/table",
        json!({"kind": "view", "samples": samples, "spec": ""}),
    );
    let id = view["rows"][0].as_u64().unwrap() as u32;
    let card = |decisions: &str| {
        e.r(
            "feat/table",
            json!({"kind": "card", "samples": samples, "id": id, "output": "t.mzfeat", "decisions": decisions, "table_sha256": digest}),
        )
    };
    let native = |decisions: &str| {
        let drawn = mzlab_feat::chem::card_draw::drawn(decisions).unwrap();
        t::card_html(
            &mut Slice(&table),
            size,
            samples,
            id,
            "t.mzfeat",
            "",
            "",
            "",
            &drawn,
            &digest,
            &mzlab_desktop::release::build(),
        )
        .unwrap()
    };
    let level = format!(
        r#"{{"schema":"feature-decisions/1","id":{id},"level":"3a","note":"","by":"user","structure":null}}"#
    );
    let accepted = format!(
        r#"{},"accepted":{{"smiles":"Oc1ccccc1O","name":"a catechol","by":"user","from":"assistant"}}}}"#,
        &level[..level.len() - 1]
    );
    let (before, with) = (card(&level), card(&accepted));
    assert_eq!(before, native(&level));
    assert_eq!(with, native(&accepted));
    let line = "<p>Accepted structure: <b>a catechol</b> · <code>Oc1ccccc1O</code> · accepted by the user · origin <code>assistant</code></p>";
    assert!(with.contains(line) && !before.contains("ccepted"));
    assert!(with.contains("Decided level: <b>L3a</b>"));
    // alone it writes no level
    let alone = card(&accepted.replace("\"level\":\"3a\"", "\"level\":\"\""));
    assert!(alone.contains(line) && !alone.contains("Decided level"));
}

mod feat_attrib;
mod feat_tags;
