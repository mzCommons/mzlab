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

/// The example with a run that names the sample of a `.wiff` by its SHA-1, as ProteoWizard writes it.
fn made_from(sha: &str) -> String {
    let ex = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../mzlab/web/esempi/FullScan-10min.mzML");
    let t = std::fs::read_to_string(ex).unwrap();
    let at = t.find("<instrumentConfigurationList").unwrap();
    let source = format!(
        "<fileDescription><fileContent/><sourceFileList count=\"1\"><sourceFile id=\"SF1\" name=\"one.wiff\" location=\"file:///x\"><cvParam cvRef=\"MS\" accession=\"MS:1000569\" name=\"SHA-1\" value=\"{sha}\"/></sourceFile></sourceFileList></fileDescription><!-- sample=1 -->"
    );
    format!("{}{source}{}", &t[..at], &t[at..])
}

#[test]
fn the_method_of_a_wiff_is_not_shown_for_another_file_with_the_same_name() {
    let dir = tempfile::tempdir().unwrap();
    let st = State::new();
    st.set_data_folder(dir.path().join("app"));
    st.set_index_folder(dir.path().join("idx")).unwrap();
    let name = "run.mzML";
    let load = |sub: &str, sha: &str| {
        let d = dir.path().join(sub);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join(name), made_from(sha)).unwrap();
        let (id, _) = st.pick(d.join(name)).unwrap();
        st.rpc("lr_put", &json!({"name": name, "fid": id}), &[])
            .unwrap();
        st.rpc("lr_index", &json!({"name": name}), &[]).unwrap();
    };
    let source = || {
        let t = text(st.rpc("lr_metodo", &json!({"name": name}), &[]).unwrap());
        serde_json::from_str::<serde_json::Value>(&t).unwrap()["source"].clone()
    };
    let (one, two) = ("a".repeat(40), "b".repeat(40));
    load("first", &one);
    let kept = super::WiffDoc {
        sha: one.clone(),
        sample: 1,
        doc: String::from("{\"schema\":\"method/1\"}"),
    };
    st.eng
        .lock()
        .unwrap()
        .wiff_docs
        .insert(name.to_string(), kept);
    assert_eq!(source(), "wiff");
    load("second", &two); // another file takes the name
    assert_ne!(source(), "wiff");
    load("third", &one); // the first one again: its method is still known
    assert_eq!(source(), "wiff");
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

/// A Waters `.EXP` is kept with the data files like a `.dam` (`lr_put`): listed with its content, or as unreadable with the reason, also by a new run of the app.
#[test]
fn a_waters_exp_is_kept_and_listed_like_a_dam() {
    let data = tempfile::tempdir().unwrap();
    let (good, cut) = (data.path().join("run.EXP"), data.path().join("cut.EXP"));
    let text_of = |n: usize| {
        format!("GENERAL INFORMATION\r\nExperimentDuration,9\r\nNumberOfFunctions,{n}\r\n\r\nFUNCTION 1\r\n\r\nFunctionType,MRM\r\nNoOfChannels,1\r\nMass(amu)_1,301.2\r\nMass2(amu)_1,111.1\r\nDwell(s)_1,0.05\r\n")
    };
    std::fs::write(&good, text_of(1)).unwrap();
    std::fs::write(&cut, text_of(2)).unwrap();
    let open = || {
        let st = State::new();
        st.set_data_folder(data.path().join("app"));
        st.set_index_folder(data.path().join("idx")).unwrap();
        st
    };
    let list = |st: &State| -> serde_json::Value {
        serde_json::from_str(&st.rpc("lr_dam_sync", &json!({}), &[]).map(text).unwrap()).unwrap()
    };
    let st = open();
    for f in [&good, &cut] {
        let (id, _) = st.pick(f.clone()).unwrap();
        let name = f.file_name().unwrap().to_str().unwrap();
        st.rpc("lr_put", &json!({"name": name, "fid": id}), &[])
            .unwrap();
    }
    let first = list(&st);
    let info = |n: &str| {
        first
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["name"] == n)
            .map(|m| m["info"].clone())
    };
    assert_eq!(
        info("run.EXP").unwrap(),
        json!({"key": "load.method.mrm", "params": {"n": 1}})
    );
    assert_eq!(info("cut.EXP").unwrap()["key"], "load.method.unreadable");
    drop(st);
    assert_eq!(list(&open()), first);
}

/// The page asks for a file of a version nobody verified from the same field on the site and in the app (`new-file-watch.js`).
#[test]
fn an_unverified_version_reaches_the_page_and_a_known_one_does_not() {
    let dir = tempfile::tempdir().unwrap();
    let st = State::new();
    st.set_data_folder(dir.path().join("app"));
    st.set_index_folder(dir.path().join("idx")).unwrap();
    let version = |declared: u32| {
        let mut raw = mzlab_rawsynth::tsq::Raw::tsq(57, 60);
        raw.declared_version = declared;
        let name = format!("v{declared}.raw");
        std::fs::write(dir.path().join(&name), raw.bytes()).unwrap();
        let (id, _) = st.pick(dir.path().join(&name)).unwrap();
        let nat = json!({"key": format!("k{declared}"), "c": 0, "id": 1, "centroid": false, "members": [{"name": name, "fid": id}]});
        st.rpc("lr_put", &json!({"name": name, "nat": nat}), &[])
            .unwrap();
        st.rpc("lr_index", &json!({"name": name}), &[]).unwrap();
        let t = text(st.rpc("lr_metodo", &json!({"name": name}), &[]).unwrap());
        let doc: serde_json::Value = serde_json::from_str(&t).unwrap();
        doc["method"]["warnings"]
            .as_array()
            .and_then(|w| w.iter().find_map(|x| x.get("version").cloned()))
    };
    assert_eq!(version(57), None);
    let mut v = version(58).unwrap();
    let head = v.as_object_mut().unwrap().remove("head").unwrap();
    assert!(head.as_str().unwrap().starts_with("0000 --"), "{head}");
    assert_eq!(
        v,
        json!({"format": "thermo-raw", "mark": "version", "found": "58", "read_as": "57"})
    );
}
