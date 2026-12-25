//! `natregistro` (one series of the instrument log of a `.raw`, `/api/registro` of `lr-method.js`) is answered by the app as by the readers module of the
//! site: the same reader (`mzlab_lettori::open`) and the same writer (`mzlab_lettori::json::chromatogram_json`, which `Sessions::chromatogram` of
//! `mzlab-lettori-wasm` calls), byte for byte. The synthetic `.raw` (`comune/thermo.rs`, invented numbers) has no status log: the TIC id walks the same
//! path (`rawreader::cromatogramma_di`), an id the file lacks gives the reader's error, a name that is not a maker's sample `err.session.fileNotFound`.
//! `mzlab-cli raw log` on the same file is the CLI leg (the site leg is `tests/test_raw_log_wasm.py`).
#[path = "shared/answer.rs"]
mod answer;

#[path = "../../mzlab-lettori/tests/common/thermo.rs"]
mod thermo;

use answer::text;
use mzlab_core::readers::{FileSet, Limits, Member};
use mzlab_desktop::State;
use serde_json::{json, Value};

/// What `mzlab-cli raw log FILE --series ID --json` gives: the document, or the key of its `error/1`.
fn cli_answer(path: &std::path::Path, id: &str) -> Result<String, String> {
    let args: Vec<String> = [
        "raw",
        "log",
        path.to_str().unwrap(),
        "--series",
        id,
        "--json",
    ]
    .map(String::from)
    .to_vec();
    let o = mzlab_cli::execute(&args);
    let out = String::from_utf8(o.stdout).unwrap();
    match o.code {
        0 => Ok(out.trim_end_matches('\n').to_string()),
        _ => Err(serde_json::from_str::<Value>(&out).unwrap()["error_key"]
            .as_str()
            .unwrap()
            .to_string()),
    }
}

/// What the site's module gives for `cromatogramma(0, id)` on the same file.
fn module_answer(path: &std::path::Path, id: &str) -> Result<String, &'static str> {
    let b = std::fs::read(path).unwrap();
    let set = FileSet {
        members: vec![Member {
            name: "x.raw".into(),
            dim: b.len() as u64,
            data: Box::new(b),
            sha1: None,
        }],
    };
    let mut l = mzlab_lettori::open(set, &Limits::desktop()).unwrap();
    l.chromatogram(0, id)
        .map(|c| mzlab_lettori::json::chromatogram_json(&c))
        .map_err(|e| e.key)
}

#[test]
fn the_app_answers_natregistro_as_the_readers_module() {
    let dir = tempfile::tempdir().unwrap();
    let raw = dir.path().join("x.raw");
    std::fs::write(&raw, thermo::Raw::tsq(63, 10).bytes()).unwrap();
    let st = State::new();
    st.set_data_folder(dir.path().join("app"));
    st.set_index_folder(dir.path().join("idx")).unwrap();
    let r = |op: &str, p: Value| st.rpc(op, &p, &[]);
    let err = |p: Value| match st.rpc("natregistro", &p, &[]) {
        Ok(_) => panic!("answered {p}"),
        Err(e) => e.key,
    };
    let (fid, _) = st.pick(raw.clone()).unwrap();
    let members = json!([{"name": "x.raw", "fid": fid}]);
    let nat = json!({"key": "k", "c": 0, "id": 0, "centroid": false, "members": members});
    r("lr_put", json!({"name": "x.raw", "nat": nat})).unwrap();

    let tic = text(r("natregistro", json!({"name": "x.raw", "serie": "TIC"})).unwrap());
    assert_eq!(tic, module_answer(&raw, "TIC").unwrap());
    assert!(tic.starts_with("{\"id\":\"TIC\",\"kind\":\"Tic\""), "{tic}");
    assert_eq!(
        Ok(tic.clone()),
        cli_answer(&raw, "TIC"),
        "the CLI writes the bytes of the app"
    );
    // twice: the reader is opened anew for each request, the bytes do not change
    assert_eq!(
        tic,
        text(r("natregistro", json!({"name": "x.raw", "serie": "TIC"})).unwrap())
    );

    let missing = "status:Ion Source/Spray Voltage (kV)";
    assert_eq!(
        Err(err(json!({"name": "x.raw", "serie": missing}))),
        module_answer(&raw, missing)
    );
    assert_eq!(
        Err(err(json!({"name": "x.raw", "serie": missing})).to_string()),
        cli_answer(&raw, missing),
        "the same error key from the CLI"
    );
    assert_eq!(
        err(json!({"name": "other.raw", "serie": "TIC"})),
        "err.session.fileNotFound"
    );
}
