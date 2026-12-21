//! `lr_metodo` and `lr_metodo_m` of the app answer as the document of the core that the site's `.wasm` and the CLI use (`rpc.unknown` before).
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::rpc::Answer;
use crate::State;
use serde_json::json;

fn text(a: Answer) -> String {
    match a {
        Answer::Text(t) => t,
        Answer::Bytes(_) => String::from("bytes"),
    }
}

#[test]
fn lr_metodo_gives_the_method_of_the_file_as_the_site_does() {
    let ex = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../mzlab/web/esempi/FullScan-10min.mzML");
    let data = tempfile::tempdir().unwrap();
    let st = State::new();
    st.set_data_folder(data.path().join("app"));
    st.set_index_folder(data.path().join("idx")).unwrap();
    let (id, _) = st.pick(ex.clone()).unwrap();
    let name = "FullScan-10min.mzML";
    let r = |op: &str, p: serde_json::Value| st.rpc(op, &p, &[]).map(text);
    r("lr_put", json!({"name": name, "fid": id})).unwrap();
    r("lr_index", json!({"name": name})).unwrap();
    let got: serde_json::Value =
        serde_json::from_str(&r("lr_metodo", json!({"name": name})).unwrap()).unwrap();
    // the document the core reads from the same bytes: the one the file carries, else the header of the file
    let bytes = std::fs::read(&ex).unwrap();
    let mut m = mzlab_core::mzmlhead::Mzml::new(bytes.clone(), bytes.len() as u64);
    let head = m.run_head(mzlab_core::method_fit::DOC_MAX as u64).unwrap();
    let want = mzlab_core::method::from_userparam(&head).or_else(|| {
        m.method(name, mzlab_core::method_fit::DOC_MAX as u64)
            .unwrap()
    });
    match want {
        Some(doc) => {
            assert_eq!(got["source"], "mzml");
            assert_eq!(
                got["method"],
                serde_json::from_str::<serde_json::Value>(&doc).unwrap()
            );
        }
        None => {
            assert_eq!(got["source"], "none");
            assert!(got["method"].is_null());
        }
    }
    // the part of a DDA file asks for the document of its file
    let part: serde_json::Value =
        serde_json::from_str(&r("lr_metodo", json!({"name": format!("{name}#MS1")})).unwrap())
            .unwrap();
    assert_eq!(part, got);
}

#[test]
fn lr_metodo_m_reads_the_buffer_of_a_method_folder() {
    let st = State::new();
    let got = st
        .rpc(
            "lr_metodo_m",
            &json!({"name": "x.m", "names": "", "lens": [], "data": ""}),
            &[],
        )
        .map(text)
        .unwrap();
    assert_eq!(got, mzlab_core::agilent::quant::metodo_m("x.m", &[]));
}

/// The rows of a `.m` folder against a run are those of the core (`check_json`), the bytes the site's `.wasm` gives.
#[test]
fn lr_metodo_m_check_gives_the_rows_of_the_core() {
    let st = State::new();
    let m = r#"{"quantification":{"compounds":[{"name":"a","ions":[{"mz":108.1}]}]}}"#;
    let run =
        r#"{"sample":{"method_file":"x.M"},"ms":{"periods":[{"experiments":[{"mz":[35,120]}]}]}}"#;
    let got = st
        .rpc(
            "lr_metodo_m_check",
            &json!({"name": "x.m", "m_doc": m, "run_doc": run}),
            &[],
        )
        .map(text)
        .unwrap();
    assert_eq!(
        got,
        mzlab_core::agilent::quant::check::check_json("x.m", m, run).unwrap()
    );
    assert!(got.contains("chk.mInRange"), "{got}");
}

/// A Thermo `.meth` picked in «Load method» is a method of the session (`lr_meth_put`), listed with the `.dam` ones, and `lr_meth_remove` drops it.
#[test]
fn a_meth_is_loaded_as_a_method_and_removed() {
    let tools = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools");
    let data = tempfile::tempdir().unwrap();
    let meth = data.path().join("fusion.meth");
    let made = std::process::Command::new("python3")
        .arg(tools.join("meth_sintetico.py"))
        .arg(&meth)
        .output()
        .is_ok_and(|o| o.status.success());
    if !made {
        // CI must run this: a missing python3 there is a failure, not a skip
        assert!(
            ["MZLAB_GOLDEN_STRICT", "CI", "GITHUB_ACTIONS"]
                .iter()
                .all(|k| std::env::var(k).is_err()),
            "python3 not available"
        );
        return;
    }
    let st = State::new();
    st.set_data_folder(data.path().join("app"));
    st.set_index_folder(data.path().join("idx")).unwrap();
    let (id, _) = st.pick(meth).unwrap();
    let r = |op: &str, p: serde_json::Value| st.rpc(op, &p, &[]).map(text);
    let put: serde_json::Value =
        serde_json::from_str(&r("lr_meth_put", json!({"name": "fusion.meth", "fid": id})).unwrap())
            .unwrap();
    assert_eq!(put[0]["name"], "fusion.meth");
    let again: serde_json::Value =
        serde_json::from_str(&r("lr_dam_sync", json!({})).unwrap()).unwrap();
    assert_eq!(again, put, "the list keeps it");
    let gone: serde_json::Value =
        serde_json::from_str(&r("lr_meth_remove", json!({"name": "fusion.meth"})).unwrap())
            .unwrap();
    assert_eq!(gone.as_array().unwrap().len(), 0);
}
