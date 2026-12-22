//! What the instrument reported while it acquired (`method/1.log`, the «Instrument events» list and the Method window) has the same bytes from the app
//! (`lr_metodo`) and from `mzlab-cli raw events`, on a synthetic Thermo `.raw` with an error log (invented texts). The site leg, with a
//! Bruker `.d` too, is `tests/test_raw_log_wasm.py`; the app opens every maker with the same readers.
#[path = "../../mzlab-lettori/tests/common/thermo.rs"]
mod thermo;

use std::path::Path;

use mzlab_desktop::rpc::Answer;
use mzlab_desktop::State;
use serde_json::json;

/// The array after `key` in a compact document: from its `[` to the bracket that closes it (the invented texts hold no bracket).
fn list<'a>(doc: &'a str, key: &str) -> &'a str {
    let at = doc
        .find(key)
        .unwrap_or_else(|| panic!("{key} not in {doc}"))
        + key.len();
    &doc[at..=at + doc[at..].find(']').unwrap()]
}

fn cli(path: &Path) -> String {
    let args = ["raw", "events", path.to_str().unwrap(), "--json"].map(String::from);
    let o = mzlab_cli::execute(&args);
    assert_eq!(o.code, 0, "{}", o.stderr);
    String::from_utf8(o.stdout).unwrap()
}

/// The answer of `lr_metodo` for the `.raw` at `f`.
fn app(dir: &Path, f: &Path) -> String {
    let st = State::new();
    st.set_data_folder(dir.join("app"));
    st.set_index_folder(dir.join("idx")).unwrap();
    let (fid, _) = st.pick(f.to_path_buf()).unwrap();
    let members = json!([{"name": "x.raw", "fid": fid}]);
    let nat = json!({"key": "k", "c": 0, "id": 0, "centroid": false, "members": members});
    st.rpc("lr_put", &json!({"name": "x.raw", "nat": nat}), &[])
        .unwrap();
    st.rpc("lr_index", &json!({"name": "x.raw"}), &[]).unwrap();
    match st.rpc("lr_metodo", &json!({"name": "x.raw"}), &[]).unwrap() {
        Answer::Text(t) => t,
        Answer::Bytes(_) => panic!("bytes"),
    }
}

#[test]
fn the_app_and_the_cli_give_the_same_events_of_a_raw() {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path().join("x.raw");
    let mut r = thermo::Raw::tsq(63, 10);
    r.errors = vec![
        (0.25, "Warning: spray unstable".into()),
        (0.7, "Vial 1 at 40 °C".into()),
    ];
    std::fs::write(&f, r.bytes()).unwrap();
    let doc = cli(&f);
    assert!(doc.contains("\"n\":2,"), "{doc}");
    let a = app(dir.path(), &f);
    assert_eq!(list(&a, "\"log\":"), list(&doc, "\"events\":"));
}
