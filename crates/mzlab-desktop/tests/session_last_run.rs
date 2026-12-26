//! The last session (`session_last.rs`): a cold start (`lr_clear` with `keep`) writes the files of the run that ends to `last-session.json`; a run that held no file leaves
//! it as it is; a full reset (no `keep`) writes nothing.
#[path = "shared/app_state.rs"]
mod app_state;

use app_state::state;
use mzlab_desktop::session_last::Last;
use mzlab_desktop::State;
use serde_json::{json, Value};
use std::path::Path;

fn rpc(st: &State, op: &str, p: Value) {
    st.rpc(op, &p, &[]).unwrap();
}

fn add(st: &State, dir: &Path, name: &str) {
    let file = dir.join(name);
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mzlab/web/esempi/FullScan-10min.mzML"),
        &file,
    )
    .unwrap();
    let (id, _) = st.pick(file).unwrap();
    rpc(st, "lr_put", json!({"name": name, "fid": id}));
}

#[test]
fn a_cold_start_keeps_the_files_of_the_run_in_order() {
    let data = tempfile::tempdir().unwrap();
    let app = data.path().join("app");
    let st = state(data.path());
    add(&st, data.path(), "b.mzML");
    add(&st, data.path(), "a.mzML");
    rpc(&st, "lr_clear", json!({"scope": "files"}));
    assert!(
        Last::load(&app).paths.is_empty(),
        "a reset of the files is not a cold start"
    );
    add(&st, data.path(), "b.mzML");
    add(&st, data.path(), "a.mzML");
    rpc(&st, "lr_clear", json!({"keep": true}));
    let names: Vec<_> = Last::load(&app)
        .paths
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["b.mzML", "a.mzML"], "the order of registration");
    // the next run opens nothing: its cold start leaves the session as it was
    let st2 = state(data.path());
    rpc(&st2, "lr_clear", json!({"keep": true}));
    assert_eq!(Last::load(&app).paths.len(), 2);
}

#[test]
fn the_order_survives_a_restart_and_a_full_reset_forgets_the_session() {
    let data = tempfile::tempdir().unwrap();
    let app = data.path().join("app");
    let st = state(data.path());
    add(&st, data.path(), "z.mzML");
    add(&st, data.path(), "a.mzML");
    // a new run reads the files of the old one: registration order, not name order
    let st2 = state(data.path());
    rpc(&st2, "lr_clear", json!({"keep": true}));
    let names: Vec<_> = Last::load(&app)
        .paths
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["z.mzML", "a.mzML"]);
    rpc(&st2, "lr_clear", json!({}));
    assert!(
        Last::load(&app).paths.is_empty(),
        "full reset retires the snapshot"
    );
}

fn info(st: &State, op: &str, p: Value) -> Value {
    match st.rpc(op, &p, &[]).unwrap() {
        mzlab_desktop::rpc::Answer::Text(t) => serde_json::from_str(&t).unwrap(),
        mzlab_desktop::rpc::Answer::Bytes(_) => panic!("{op} answers text"),
    }
}

#[test]
fn the_work_of_the_run_comes_back_with_its_files() {
    let data = tempfile::tempdir().unwrap();
    let app = data.path().join("app");
    let st = state(data.path());
    add(&st, data.path(), "a.mzML");
    add(&st, data.path(), "gone.mzML");
    let nb = json!({"_t": 1, "ops": ["kept"], "session": [{"file": "a.mzML"}]}).to_string();
    rpc(&st, "lr_kv_set", json!({"key": "notebook", "value": nb}));
    std::fs::remove_file(data.path().join("gone.mzML")).unwrap();
    // the next run starts empty
    let st = state(data.path());
    rpc(&st, "lr_clear", json!({"keep": true}));
    assert!(info(&st, "lr_kv_get", json!({"key": "notebook"}))["value"].is_null());
    assert!(mzlab_desktop::session_work::has_work(&app));
    // and one after it, with no file open, does not lose the session
    let st = state(data.path());
    rpc(&st, "lr_clear", json!({"keep": true}));
    assert_eq!(
        info(&st, "lr_session_back", json!({}))["n"],
        1,
        "the file still there"
    );
    let got = info(&st, "lr_kv_get", json!({"key": "notebook"}));
    let got: Value = serde_json::from_str(got["value"].as_str().unwrap()).unwrap();
    assert_eq!(got["ops"], json!(["kept"]));
    assert!(
        got["_t"].as_u64().unwrap() > 1,
        "newer than any copy waiting in the page"
    );
    // the same after a restart: it is on the disk
    let st = state(data.path());
    assert!(info(&st, "lr_kv_get", json!({"key": "notebook"}))["value"].is_string());
}

#[test]
fn a_last_session_with_only_paths_gives_nothing_back() {
    let data = tempfile::tempdir().unwrap();
    let st = state(data.path());
    let app = data.path().join("app");
    Last::keep(&app, vec![data.path().join("a.mzML")]).unwrap();
    assert!(!mzlab_desktop::session_work::has_work(&app));
    assert_eq!(info(&st, "lr_session_back", json!({}))["n"], 0);
}

fn save_notebook(st: &State, nb: Value) {
    rpc(
        st,
        "lr_kv_set",
        json!({"key": "notebook", "value": nb.to_string()}),
    );
}

#[test]
fn the_drawing_of_a_run_without_files_waits_beside_the_earlier_session() {
    let data = tempfile::tempdir().unwrap();
    let app = data.path().join("app");
    let ket = json!({"mol0": {"type": "molecule", "atoms": [{"label": "C"}]}}).to_string();
    let st = state(data.path());
    add(&st, data.path(), "a.mzML");
    save_notebook(&st, json!({"_t": 1, "ops": ["kept"]}));
    // a run that only draws, and stops without a word
    let st = state(data.path());
    rpc(&st, "lr_clear", json!({"keep": true}));
    assert!(!mzlab_desktop::session_work::has_drawing(&app));
    save_notebook(
        &st,
        json!({"_t": 2, "ket": ket, "drawName": "mine", "ops": []}),
    );
    let st = state(data.path());
    rpc(&st, "lr_clear", json!({"keep": true}));
    assert!(mzlab_desktop::session_work::has_drawing(&app));
    assert_eq!(
        info(&st, "lr_drawing_back", json!({}))["drawing"],
        json!({"ket": ket, "drawName": "mine"})
    );
    // one more start with nothing done loses neither
    let st = state(data.path());
    rpc(&st, "lr_clear", json!({"keep": true}));
    assert!(mzlab_desktop::session_work::has_drawing(&app));
    assert_eq!(info(&st, "lr_session_back", json!({}))["n"], 1);
}

#[test]
fn work_that_cannot_be_kept_is_not_cleared() {
    let data = tempfile::tempdir().unwrap();
    let app = data.path().join("app");
    let st = state(data.path());
    add(&st, data.path(), "a.mzML");
    save_notebook(&st, json!({"_t": 1, "ops": ["kept"]}));
    let block = app.join("last-session.json.part"); // a folder where the temp file goes: the write fails, as on a full disk
    std::fs::create_dir(&block).unwrap();
    let st = state(data.path());
    assert_eq!(info(&st, "lr_clear", json!({"keep": true}))["stay"], true);
    assert_eq!(
        info(&st, "lr_boot", json!({})).as_array().unwrap().len(),
        1,
        "its file is still there"
    );
    assert!(info(&st, "lr_kv_get", json!({"key": "notebook"}))["value"].is_string());
    std::fs::remove_dir(&block).unwrap();
    assert!(info(&st, "lr_clear", json!({"keep": true}))["stay"].is_null());
    assert!(mzlab_desktop::session_work::has_work(&app));
}

/// The work on the files of a `.zip` comes back too: the session names the archive, and what the system cleared from the temp folder is unpacked again at its place.
#[test]
fn the_files_of_a_zip_come_back_after_the_temp_folder_is_cleared() {
    let data = tempfile::tempdir().unwrap();
    let app = data.path().join("app");
    let st = state(data.path());
    let zip = data.path().join("runs.zip");
    let made = mzlab_core::zip::zip_stored(&[("x/a.mzML", b"<mzML></mzML>")]).unwrap();
    std::fs::write(&zip, &made).unwrap();
    let id = st.pick_zip(&zip).unwrap()[0].0;
    rpc(&st, "lr_put", json!({"name": "a.mzML", "fid": id}));
    rpc(
        &st,
        "lr_kv_set",
        json!({"key": "notebook", "value": "{\"notes\":\"mine\"}"}),
    );
    let stored = std::fs::read(app.join("files.json")).unwrap();
    let stored: Value = serde_json::from_slice(&stored).unwrap();
    let file = Path::new(stored["a.mzML"]["path"].as_str().unwrap()).to_path_buf();

    let st = state(data.path());
    rpc(&st, "lr_clear", json!({"keep": true}));
    assert_eq!(Last::load(&app).paths, std::slice::from_ref(&zip));
    std::fs::remove_dir_all(file.parent().unwrap().parent().unwrap()).unwrap();
    // the archive is not whole: the page is told and nothing changes
    std::fs::write(&zip, &made[..40]).unwrap();
    assert!(st.rpc("lr_session_back", &json!({}), &[]).is_err());
    std::fs::write(&zip, &made).unwrap();
    rpc(&st, "lr_session_back", json!({}));
    assert_eq!(std::fs::read(&file).unwrap(), b"<mzML></mzML>");
    let kv = std::fs::read_to_string(app.join("kv.json")).unwrap();
    assert!(kv.contains("mine"), "{kv}");

    // the run after it keeps the same session, and a full reset forgets the archive
    let st = state(data.path());
    rpc(&st, "lr_clear", json!({"keep": true}));
    assert_eq!(Last::load(&app).paths, [zip]);
    rpc(&st, "lr_clear", json!({}));
    assert!(!app.join("zips.json").exists() && !app.join("last-session.json").exists());
}
