//! The lock mass correction left out in the app (op `lr_lock_mass_set`, `rpc_functions.rs`): the same points, scans and `run` in the index as `mzlab-cli --lock-mass off`, the corrected index
//! byte for byte when it is back, and another sample of the same package untouched. The wasm leg is `tests/test_lettori_parita_uep.py`.
use mzlab_desktop::rpc::Answer;
use mzlab_desktop::State;
use serde_json::{json, Value};
use std::path::Path;

#[path = "../../mzlab-lettori/tests/common_uep/mod.rs"]
mod common_uep;

fn text(st: &State, op: &str, p: Value) -> String {
    match st.rpc(op, &p, &[]).unwrap() {
        Answer::Text(t) => t,
        Answer::Bytes(_) => panic!("bytes"),
    }
}

/// The index `mzlab-cli` makes of the first sample.
fn cli(run: &Path, cache: &Path, more: &[&str]) -> Vec<u8> {
    let (run, dir) = (run.to_string_lossy(), cache.to_string_lossy());
    let ask = ["file", "items", &run, "--sample", "1", "--cache", &dir];
    let args: Vec<String> = [&ask, more]
        .concat()
        .iter()
        .map(|s| s.to_string())
        .collect();
    let o = mzlab_cli::execute(&args);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let made = std::fs::read_dir(cache)
        .unwrap()
        .flatten()
        .map(|e| e.path());
    let mut made = made.filter(|p| p.extension().is_some_and(|x| x == "mzidx"));
    std::fs::read(made.next().unwrap()).unwrap()
}

/// The same index but for `source`, which holds the name of the file: in the CLI the package and the sample, in the app the sample.
fn same(a: &[u8], b: &[u8]) -> bool {
    let parts = |v: &[u8]| {
        let at = u64::from_le_bytes(v[16..24].try_into().unwrap()) as usize;
        let meta: Value = serde_json::from_slice(&v[at..]).unwrap();
        (
            v[64..at].to_vec(),
            meta["run"].clone(),
            meta["sections"].clone(),
        )
    };
    parts(a) == parts(b)
}

#[test]
fn the_app_leaves_the_correction_out_like_the_cli() {
    let data = tempfile::tempdir().unwrap();
    let at = |n: &str| data.path().join(n);
    let run = at("run.uep");
    std::fs::write(
        &run,
        common_uep::package(&common_uep::pair(), common_uep::Ending::Index),
    )
    .unwrap();
    let st = State::new();
    st.set_data_folder(at("app"));
    st.set_index_folder(at("idx")).unwrap();
    let (id, _) = st.pick(run.clone()).unwrap();
    let list: Value = serde_json::from_str(&text(
        &st,
        "natsamples",
        json!({"members": [{"name": "run.uep", "fid": id}]}),
    ))
    .unwrap();
    let ids: Vec<u64> = list["samples"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].as_u64().unwrap())
        .collect();
    for (c, (name, id_of)) in ["one.mzML", "two.mzML"].iter().zip(&ids).enumerate() {
        let nat = json!({"key": "k", "c": c, "id": id_of, "centroid": false, "members": [{"name": "run.uep", "fid": id}]});
        text(&st, "lr_put", json!({"name": name, "nat": nat}));
        text(&st, "lr_index", json!({"name": name}));
    }
    let index = |n: &str| std::fs::read(at("idx").join(format!("{n}.mzidx"))).unwrap();
    let state = |n: &str| {
        let items = text(&st, "lr_items", json!({"name": n, "sample": {}}));
        let items: Value = serde_json::from_str(&items).unwrap();
        items[0]["info"]["lock_mass"]
            .as_str()
            .unwrap_or("")
            .to_string()
    };
    let (one, two) = (index("one.mzML"), index("two.mzML"));
    assert_eq!(state("one.mzML"), "applied");
    assert!(
        same(&one, &cli(&run, &at("on"), &[])),
        "the corrected index is not the one of the CLI"
    );

    text(
        &st,
        "lr_lock_mass_set",
        json!({"name": "one.mzML", "off": true}),
    );
    assert!(!at("idx/one.mzML.mzidx").exists());
    text(&st, "lr_index", json!({"name": "one.mzML"}));
    assert_eq!(
        (state("one.mzML"), state("two.mzML")),
        ("off".into(), "applied".into())
    );
    let off = cli(&run, &at("off"), &["--lock-mass", "off"]);
    assert!(
        same(&index("one.mzML"), &off),
        "the index is not the one of the CLI"
    );
    assert!(index("one.mzML") != one && index("two.mzML") == two);

    text(
        &st,
        "lr_lock_mass_set",
        json!({"name": "one.mzML", "off": false}),
    );
    text(&st, "lr_index", json!({"name": "one.mzML"}));
    assert!(index("one.mzML") == one, "the corrected index is not back");
}
