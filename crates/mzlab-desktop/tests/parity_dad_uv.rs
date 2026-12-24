//! The op `lr_pda_uv` of the app (the UV-Vis slot of a feature) gives the bytes of `mzlab_core::uvfeat` on the same DAD, with and without a blank run, a given and an unmatched delay;
//! `mzlab-cli table uv` prints the same function (`table_uv_cmd_tests.rs`) and the site runs it as `item_pda_uv`.
use mzlab_core::mzmlhead::Mzml;
use mzlab_desktop::rpc::Answer;
use mzlab_desktop::State;
use serde_json::json;
use std::path::{Path, PathBuf};

const NAME: &str = "FullScan-10min.mzML";
const QUERY: &str =
    r#"{"id":1,"mz":300.1,"rt":3.0,"others":[[1,300.1,3.0],[2,301.2,3.02],[3,150.0,9.0]]}"#;

fn example() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../mzlab/web/esempi")
        .join(NAME)
}

fn dad() -> std::sync::Arc<mzlab_core::wiff::dad::DadData> {
    let f = std::fs::File::open(example()).unwrap();
    let size = f.metadata().unwrap().len();
    mzlab_core::itemroutes::pda_dad(&mut Mzml::new(f, size)).unwrap()
}

#[test]
fn the_app_op_holds_the_bytes_of_the_core_function() {
    let dir = tempfile::tempdir().unwrap();
    let st = State::new();
    st.set_data_folder(dir.path().join("app"));
    st.set_index_folder(dir.path().join("idx")).unwrap();
    let (fid, _) = st.pick(example()).unwrap();
    st.rpc("lr_put", &json!({"name": NAME, "fid": fid}), &[])
        .unwrap();
    st.rpc("lr_index", &json!({"name": NAME}), &[]).unwrap();
    let d = dad();
    let text = |a: Answer| match a {
        Answer::Text(t) => t,
        Answer::Bytes(_) => panic!("bytes"),
    };
    // a given delay is `user`; no delay is the engine's estimate, `auto` or `none` (the same answer as `lr_delay`, taken by `delay_from_answer`)
    let est = mzlab_core::uvfeat::delay_from_answer(&text(
        st.rpc("lr_delay", &json!({"name": NAME}), &[]).unwrap(),
    ));
    // a part of a mixed file has the delay of its file
    let part = st
        .rpc("lr_delay", &json!({"name": format!("{NAME}#MS1 pos")}), &[])
        .unwrap();
    assert_eq!(
        text(part),
        text(st.rpc("lr_delay", &json!({"name": NAME}), &[]).unwrap())
    );
    for (blank, given) in [
        ("", Some(0.02)),
        (NAME, Some(0.0)),
        ("", None),
        (NAME, None),
    ] {
        let mut p = json!({"name": NAME, "blank": blank, "query": QUERY});
        if let Some(g) = given {
            p["delay"] = json!(g);
        }
        let got = text(st.rpc("lr_pda_uv", &p, &[]).unwrap());
        let (delay, source) = given.map_or((est.0, est.1), |g| (g, "user"));
        let b = (!blank.is_empty()).then_some(&*d);
        let want = mzlab_core::uvfeat::uv_feature_json(&d, b, QUERY, delay, source).unwrap();
        assert_eq!(got, want, "{blank:?} {given:?}");
        assert!(got.starts_with("{\"schema\":\"feature-uv/1\""), "{got}");
    }
    // a query the table did not make is the engine's error, not a made-up answer
    assert!(st
        .rpc(
            "lr_pda_uv",
            &json!({"name": NAME, "query": "{}", "delay": 0.0}),
            &[]
        )
        .is_err());
}
