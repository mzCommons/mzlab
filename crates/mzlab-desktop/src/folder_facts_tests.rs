//! `lr_samples` / `variables` in the app: two folders of the disk are two groups named after them, and no path comes back.
#![allow(clippy::unwrap_used)]

use crate::rpc::Answer;
use crate::State;
use serde_json::{json, Value};

#[test]
fn the_files_are_grouped_by_the_folder_they_are_in() {
    let ex = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../mzlab/web/esempi/FullScan-10min.mzML");
    let data = tempfile::tempdir().unwrap();
    let st = State::new();
    st.set_data_folder(data.path().join("app"));
    st.set_index_folder(data.path().join("idx")).unwrap();
    for (dir, name) in [
        ("batch1", "a.mzML"),
        ("batch1", "b.mzML"),
        ("batch2", "c.mzML"),
    ] {
        let d = data.path().join(dir);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::copy(&ex, d.join(name)).unwrap();
        let (id, _) = st.pick(d.join(name)).unwrap();
        st.rpc("lr_put", &json!({"name": name, "fid": id}), &[])
            .unwrap();
    }
    let body = json!({"files": [{"name": "a.mzML"}, {"name": "b.mzML"}, {"name": "c.mzML"}, {"name": "absent.mzML"}]});
    let ask = json!({"cop": "variables", "body": body.to_string()});
    let Answer::Text(t) = st.rpc("lr_samples", &ask, &[]).unwrap() else {
        panic!("text expected")
    };
    let v: Value = serde_json::from_str(&t).unwrap();
    let all = v["variables"].as_array().unwrap();
    let var = all.iter().find(|x| x["id"] == "folder").unwrap();
    assert_eq!(var["values"][0]["label"], "batch1");
    assert_eq!(var["values"][0]["files"], json!([0, 1]));
    assert_eq!(var["values"][1]["label"], "batch2");
    assert_eq!(var["without"], json!([3]));
    assert!(!t.contains(&*data.path().to_string_lossy()));
}
