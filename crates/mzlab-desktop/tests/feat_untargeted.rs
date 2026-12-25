//! The routes `feat/untargeted/*` of the app give the same bytes as the steps of the `.wasm` `untargeted` (`mzlab_ops::run::feat::untargeted`) run directly on the same
//! `.mzidx`: the `.mzfeatf` of every file and the `.mzfeat` of the series, on the high-resolution examples.
#[path = "shared/answer.rs"]
mod answer;

use answer::text;
use std::fs::File;
use std::path::Path;

use mzlab_core::budget::MemBudget;
use mzlab_core::idxread::Index;
use mzlab_desktop::State;
use mzlab_feat::untargeted::pipeline::UntParams;
use mzlab_ops::run::feat::untargeted;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

const NAMES: [&str; 2] = ["HRMS-0min.mzML", "HRMS-10min.mzML"];
// the examples are small and weak: thresholds well under the defaults of the batch of mzmine
const PARAMS: &str = r#"{"engine":"untargeted","adap":{"noise":1000,"min_group_intensity":1000,"min_highest":3000},"resolve":{"min_abs_height":3000}}"#;
/// The same with the opt-in correlation of the identity links (`ident.min_corr`).
const PARAMS_CORR: &str = r#"{"engine":"untargeted","adap":{"noise":1000,"min_group_intensity":1000,"min_highest":3000},"resolve":{"min_abs_height":3000},"ident":{"min_corr":0.8}}"#;

fn sha(b: &[u8]) -> String {
    Sha256::digest(b)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect()
}

fn open(path: &Path) -> Index<File> {
    let f = File::open(path).unwrap();
    let size = f.metadata().unwrap().len();
    Index::open(f, size).unwrap()
}

struct Held(Vec<Vec<u8>>);

impl mzlab_feat::slabs::Stored for Held {
    fn count(&self) -> usize {
        self.0.len()
    }
    fn bytes(&mut self, k: usize) -> mzlab_core::Result<Vec<u8>> {
        Ok(self.0[k].clone())
    }
}

#[test]
fn the_routes_give_the_bytes_of_the_steps() {
    routes_match(PARAMS);
}

/// The option reaches the app like the `.wasm`: the routes give the bytes of the steps run with it.
#[test]
fn the_routes_give_the_bytes_of_the_steps_with_the_ident_correlation() {
    routes_match(PARAMS_CORR);
}

fn routes_match(params: &str) {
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
    let paths: Vec<_> = NAMES
        .iter()
        .map(|n| st.indexer().unwrap().path(n).unwrap())
        .collect();
    let p = UntParams::from_json(params).unwrap();
    let call = |op: &str, v: Value| -> Value {
        serde_json::from_str(&text(st.rpc(op, &v, &[]).unwrap())).unwrap()
    };
    let mut stored = Vec::new();
    for (n, path) in NAMES.iter().zip(&paths) {
        let mut direct = Vec::new();
        untargeted::detect_to(&mut open(path), n, &p, &mut direct).unwrap();
        let got = call(
            "feat/untargeted/detect",
            json!({"name": n, "params": params}),
        );
        assert_eq!(got["sha256"], sha(&direct), "{n}");
        stored.push(direct);
    }
    let mut table = Vec::new();
    let budget = MemBudget::mb(mzlab_core::budget::NATIVE_BUDGET_MB as f64);
    untargeted::align_to(
        &mut Held(stored),
        &budget,
        &p,
        |k| Ok(open(&paths[k])),
        &mut table,
    )
    .unwrap();
    let got = call(
        "feat/untargeted/align",
        json!({"names": NAMES, "params": params}),
    );
    assert_eq!(got["sha256"], sha(&table));
    assert_eq!(got["bytes"], table.len());
    // a recipe of another engine is refused with the key of the page
    let bad = st.rpc(
        "feat/untargeted/detect",
        &json!({"name": NAMES[0], "params": "{\"engine\":\"x\"}"}),
        &[],
    );
    assert!(bad.is_err());
}

/// `feat/formula_id` answers the JSON `formula_id/1` of the module (caffeine, [M+H]+, the pattern from the natural abundances) and refuses mismatched arrays.
#[test]
fn the_route_formula_id_gives_the_json_of_the_module() {
    let st = State::new();
    let ask = |v: Value| st.rpc("feat/formula_id", &v, &[]);
    let v = json!({
        "mz": [195.0876520311805, 196.09015386499837, 197.09225064161305],
        "y": [1000000.0, 103166.01515119415, 8936.76966493754],
        "feature_mz": 195.0876520311805,
        "params": "",
    });
    let got: Value = serde_json::from_str(&text(ask(v).unwrap())).unwrap();
    assert_eq!(got["v"], "formula_id/1");
    assert_eq!(got["candidates"][0]["neutral"], "C8H10N4O2");
    assert_eq!(got["chosen"], 0);
    assert!(ask(json!({"mz": [195.0], "y": [], "feature_mz": 195.0})).is_err());
}
