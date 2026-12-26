//! The operations of the page's engine (`rpc`) on an example file: register, index, list, open the index in a slot of the session, ask a route; the files and
//! the notebook survive a new `State` on the same folder.
#[path = "shared/answer.rs"]
mod answer;

use answer::text;
use mzlab_desktop::rpc::Answer;
use mzlab_desktop::State;
use serde_json::json;
use std::path::Path;

#[test]
fn register_index_open_and_route() {
    let ex =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mzlab/web/esempi/FullScan-10min.mzML");
    let data = tempfile::tempdir().unwrap();
    let st = State::new();
    st.set_data_folder(data.path().join("app"));
    st.set_index_folder(data.path().join("idx")).unwrap();
    let (id, _) = st.pick(ex.clone()).unwrap();
    let name = "FullScan-10min.mzML";
    let r = |op: &str, p: serde_json::Value| st.rpc(op, &p, &[]);
    assert_eq!(text(r("lr_boot", json!({})).unwrap()), "[]");
    let put: serde_json::Value = serde_json::from_str(&text(
        r("lr_put", json!({"name": name, "fid": id})).unwrap(),
    ))
    .unwrap();
    assert!(put["size"].as_u64().unwrap() > 1000);
    r("lr_index", json!({"name": name})).unwrap();
    let entry = text(r("lr_entry", json!({"name": name})).unwrap());
    assert!(entry.contains("\"kind\":\"full\""), "{entry}");
    assert!(
        text(r("idxopen", json!({"slot": 0, "name": name})).unwrap()).contains("\"scans\":1110")
    );
    let tic = text(
        r(
            "route",
            json!({"slot": 0, "path": "/api/chrom", "query": "?k=0&kind=tic&level=1"}),
        )
        .unwrap(),
    );
    assert!(tic.starts_with("{\"rt\":["), "{tic}");
    assert_eq!(
        text(
            r(
                "route",
                json!({"slot": 9, "path": "/api/chrom", "query": ""})
            )
            .unwrap()
        ),
        "",
        "a slot that is not open is not answered"
    );
    // api/channels reads the chromatograms of the mzML too (op `canali`, as the wasm engine); the plain route then serves the same channels from the cache
    let channels = text(r("canali", json!({"slot": 0, "name": name, "fid": id})).unwrap());
    assert!(
        channels.starts_with("{\"schema\":\"channels/1\""),
        "{channels}"
    );
    assert_eq!(
        text(
            r(
                "route",
                json!({"slot": 0, "path": "/api/channels", "query": "?k=0"})
            )
            .unwrap()
        ),
        channels
    );
    assert!(r("nope", json!({})).is_err());
    let tic_of = |pol: i64| {
        r("idxopen", json!({"slot": 1, "name": name, "pol": pol})).unwrap();
        text(
            r(
                "route",
                json!({"slot": 1, "path": "/api/chrom", "query": "?k=0&kind=tic&level=1"}),
            )
            .unwrap(),
        )
    };
    assert_eq!(tic_of(0), tic, "pol 0 = every section");
    assert_ne!(
        tic_of(-1),
        tic,
        "pol is applied to the index as set_polarity of the wasm does"
    );
    let space: serde_json::Value =
        serde_json::from_str(&text(r("lr_space", json!({"free": "derived"})).unwrap())).unwrap();
    assert_eq!(
        space["idx"], 0,
        "free = \"derived\" removes every index, as the wasm does: {space}"
    );
    r("lr_index", json!({"name": name})).unwrap(); // made again from the source for the rest of the test
    r(
        "lr_kv_set",
        json!({"key": "notebook", "value": "{\"session\":[]}"}),
    )
    .unwrap();

    let st2 = State::new(); // a new run of the app on the same folders
    st2.set_data_folder(data.path().join("app"));
    st2.set_index_folder(data.path().join("idx")).unwrap();
    let boot = text(st2.rpc("lr_boot", &json!({}), &[]).unwrap());
    assert!(boot.contains("\"indexed\":true"), "{boot}");
    assert!(text(
        st2.rpc("lr_kv_get", &json!({"key": "notebook"}), &[])
            .unwrap()
    )
    .contains("session"));
    st2.rpc("lr_clear", &json!({}), &[]).unwrap();
    assert_eq!(text(st2.rpc("lr_boot", &json!({}), &[]).unwrap()), "[]");
    assert!(ex.exists(), "the file of the student is never touched");
}

#[test]
fn validate_mzml_gives_the_bytes_of_the_command_line_report() {
    let ex =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mzlab/web/esempi/FullScan-10min.mzML");
    let data = tempfile::tempdir().unwrap();
    let st = State::new();
    st.set_data_folder(data.path().join("app"));
    st.set_index_folder(data.path().join("idx")).unwrap();
    let (id, _) = st.pick(ex.clone()).unwrap();
    let name = "FullScan-10min.mzML";
    st.rpc("lr_put", &json!({"name": name, "fid": id}), &[])
        .unwrap();
    let got = text(st.rpc("lr_valida", &json!({"name": name}), &[]).unwrap());
    let report = mzlab_core::mzml_validate::validate(std::fs::File::open(&ex).unwrap()).unwrap();
    assert_eq!(got, mzlab_core::mzml_validate::json_un_file(name, &report));
    assert!(got.starts_with("{\"schema\":\"mzml-validation/1\",\"files\":[{\"file\":\"FullScan-10min.mzML\",\"valid\":"), "{got}");
    assert!(
        st.rpc("lr_valida", &json!({"name": "absent.mzML"}), &[])
            .is_err(),
        "a file that is not in the list"
    );
}

#[test]
fn a_file_given_again_is_told_by_its_bytes() {
    let ex =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mzlab/web/esempi/FullScan-10min.mzML");
    let data = tempfile::tempdir().unwrap();
    let st = State::new();
    st.set_data_folder(data.path().join("app"));
    st.set_index_folder(data.path().join("idx")).unwrap();
    // the same name and size in another folder, one byte apart near the start
    let mut bytes = std::fs::read(&ex).unwrap();
    let copy = data.path().join("copy.mzML");
    std::fs::write(&copy, &bytes).unwrap();
    bytes[600] ^= 1;
    let other = data.path().join("other.mzML");
    std::fs::write(&other, &bytes).unwrap();
    let id = |p: &Path| st.pick(p.to_path_buf()).unwrap().0;
    st.rpc("lr_put", &json!({"name": "S.mzML", "fid": id(&ex)}), &[])
        .unwrap();
    st.rpc("lr_index", &json!({"name": "S.mzML"}), &[]).unwrap();
    let same = |p: &Path| {
        text(
            st.rpc("lr_same", &json!({"name": "S.mzML", "fid": id(p)}), &[])
                .unwrap(),
        )
    };
    assert_eq!(same(&copy), "{\"same\":true}");
    assert_eq!(same(&other), "{\"same\":false}");
}

#[test]
fn a_file_warmed_ahead_is_hidden_and_claimed_with_the_same_index() {
    let ex =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mzlab/web/esempi/FullScan-10min.mzML");
    let data = tempfile::tempdir().unwrap();
    let st = State::new();
    st.set_data_folder(data.path().join("app"));
    st.set_index_folder(data.path().join("idx")).unwrap();
    let (id, _) = st.pick(ex).unwrap();
    let name = "FullScan-10min.mzML";
    let r = |op: &str, p: serde_json::Value| st.rpc(op, &p, &[]);
    let w: serde_json::Value = serde_json::from_str(&text(
        r("lr_warm", json!({"name": name, "fid": id})).unwrap(),
    ))
    .unwrap();
    assert!(w["size"].as_u64().unwrap() > 1000, "{w}");
    assert_eq!(
        text(r("lr_boot", json!({})).unwrap()),
        "[]",
        "a warm file is not in the list"
    );
    assert!(
        text(r("lr_warm", json!({"name": name, "fid": id})).unwrap()).contains("skipped"),
        "same file, nothing to redo"
    );
    let hit: serde_json::Value = serde_json::from_str(&text(
        r("lr_warm_claim", json!({"name": name, "fid": id})).unwrap(),
    ))
    .unwrap();
    assert_eq!(hit["hit"], true, "{hit}");
    let entry = text(r("lr_entry", json!({"name": name})).unwrap());
    assert!(entry.contains("\"kind\":\"full\""), "{entry}");
    assert!(
        text(r("lr_boot", json!({})).unwrap()).contains(name),
        "after the claim it is a normal file"
    );
    let miss = text(r("lr_warm_claim", json!({"name": name, "fid": id})).unwrap());
    assert_eq!(miss, "{\"hit\":false}", "a claim is used once");
}

#[test]
fn molecules_of_the_user_are_a_canonical_file_that_a_session_clear_leaves_alone() {
    let data = tempfile::tempdir().unwrap();
    let st = State::new();
    st.set_data_folder(data.path().join("app"));
    let r = |op: &str, p: serde_json::Value| text(st.rpc(op, &p, &[]).unwrap());
    assert!(
        r("lr_molecules_archive", json!({"mop": "read", "body": ""})).contains("\"molecules\":[]")
    );
    let doc = r#"{"schema":"molecules/1","molecules":[{"name":"Exampline","formula":"C10H15NO"}]}"#;
    assert_eq!(
        r("lr_molecules_archive", json!({"mop": "write", "body": doc})),
        "{}"
    );
    r("lr_clear", json!({}));
    let file = std::fs::read_to_string(data.path().join("app/molecules.json")).unwrap();
    assert_eq!(
        r("lr_molecules_archive", json!({"mop": "read", "body": ""})),
        file,
        "the page gets the bytes of the file"
    );
    assert!(
        file.starts_with("{\"schema\":\"molecules/1\",\"molecules\":[{")
            && file.contains("\"id\":\"u:"),
        "{file}"
    );
    let st2 = State::new();
    st2.set_data_folder(data.path().join("app"));
    assert_eq!(
        text(
            st2.rpc(
                "lr_molecules_archive",
                &json!({"mop": "read", "body": ""}),
                &[]
            )
            .unwrap()
        ),
        file,
        "a new run reads it back"
    );
    assert!(
        st2.rpc(
            "lr_molecules_archive",
            &json!({"mop": "write", "body": "{}"}),
            &[]
        )
        .is_err(),
        "a document that is not molecules/1 is refused"
    );
}

#[test]
fn uploading_the_same_name_again_is_found_by_its_new_size() {
    let data = tempfile::tempdir().unwrap();
    let st = State::new();
    st.set_data_folder(data.path().join("app"));
    let first = st
        .upload_chunk("again.mzML", 0, 3, None, b"abc")
        .unwrap()
        .unwrap();
    assert_eq!(st.find("again.mzML", 3), Some(first));
    let second = st
        .upload_chunk("again.mzML", 0, 5, None, b"abcde")
        .unwrap()
        .unwrap();
    assert_eq!(second, first, "same path, same number");
    assert_eq!(
        st.find("again.mzML", 5),
        Some(first),
        "the lookup by the new size works"
    );
    assert_eq!(st.find("again.mzML", 3), None, "the old size is gone");
}

#[test]
fn a_file_sent_again_with_its_date_is_not_written_again() {
    let data = tempfile::tempdir().unwrap();
    let st = State::new();
    st.set_data_folder(data.path().join("app"));
    let t = 1_700_000_000_123u64;
    let first = st
        .upload_chunk("uno.D~AcqData~MSScan.bin", 0, 3, Some(t), b"abc")
        .unwrap()
        .unwrap();
    let path = data.path().join("app/files/uno.D~AcqData~MSScan.bin");
    let ms = |p: &Path| {
        std::fs::metadata(p)
            .unwrap()
            .modified()
            .unwrap()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64
    };
    assert_eq!(ms(&path), t, "the received file keeps the date of the File");
    let again = st
        .upload_chunk("uno.D~AcqData~MSScan.bin", 0, 3, Some(t), b"xyz")
        .unwrap()
        .unwrap();
    assert_eq!(again, first, "same path, same number");
    assert_eq!(
        std::fs::read(&path).unwrap(),
        b"abc",
        "same name, size and date: the first piece is not written"
    );
    st.upload_chunk("uno.D~AcqData~MSScan.bin", 0, 3, Some(t + 1), b"xyz")
        .unwrap()
        .unwrap();
    assert_eq!(
        (std::fs::read(&path).unwrap(), ms(&path)),
        (b"xyz".to_vec(), t + 1),
        "another date: the file is written again"
    );
}

/// Three neutral-loss scans of 44, 98 and 44 Da with one point each, the total of the scan 10, 20 and 30.
fn neutral_loss_run() -> String {
    let array = |term: &str, value: &str| {
        format!("<binaryDataArray encodedLength=\"12\"><cvParam cvRef=\"MS\" accession=\"MS:1000523\" name=\"64-bit float\"/><cvParam cvRef=\"MS\" accession=\"MS:1000576\" name=\"no compression\"/><cvParam cvRef=\"MS\" accession=\"{term}\" name=\"a\"/><binary>{value}</binary></binaryDataArray>")
    };
    let scan = |i: usize, loss: f64| {
        // 100.0, then 10.0, 20.0 or 30.0
        let arrays = [
            array("MS:1000514", "AAAAAAAAWUA="),
            array(
                "MS:1000515",
                ["AAAAAAAAJEA=", "AAAAAAAANEA=", "AAAAAAAAPkA="][i],
            ),
        ]
        .concat();
        format!("<spectrum index=\"{i}\" id=\"scan={}\" defaultArrayLength=\"1\"><cvParam cvRef=\"MS\" accession=\"MS:1000511\" name=\"ms level\" value=\"2\"/><cvParam cvRef=\"MS\" accession=\"MS:1000326\" name=\"constant neutral loss spectrum\"/><cvParam cvRef=\"MS\" accession=\"MS:1000130\" name=\"positive scan\"/><cvParam cvRef=\"MS\" accession=\"MS:1000127\" name=\"centroid spectrum\"/><scanList count=\"1\"><scan><cvParam cvRef=\"MS\" accession=\"MS:1000016\" name=\"scan start time\" value=\"{}\" unitCvRef=\"UO\" unitAccession=\"UO:0000031\" unitName=\"minute\"/></scan></scanList><precursorList count=\"1\"><precursor><selectedIonList count=\"1\"><selectedIon><cvParam cvRef=\"MS\" accession=\"MS:1000744\" name=\"selected ion m/z\" value=\"{loss}\"/></selectedIon></selectedIonList></precursor></precursorList><binaryDataArrayList count=\"2\">{arrays}</binaryDataArrayList></spectrum>", i + 1, i + 1)
    };
    format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<mzML xmlns=\"http://psi.hupo.org/ms/mzml\" version=\"1.1.0\"><run id=\"r\"><spectrumList count=\"3\" defaultDataProcessingRef=\"d\">{}{}{}</spectrumList></run></mzML>", scan(0, 44.0), scan(1, 98.0), scan(2, 44.0))
}

/// The page opens `file#NL 44` with `part`: the app answers with the scans of that experiment, as `set_part` of the wasm does.
#[test]
fn a_slot_of_one_experiment_answers_with_its_scans() {
    let data = tempfile::tempdir().unwrap();
    let file = data.path().join("nl.mzML");
    std::fs::write(&file, neutral_loss_run()).unwrap();
    let st = State::new();
    st.set_data_folder(data.path().join("app"));
    st.set_index_folder(data.path().join("idx")).unwrap();
    let (id, _) = st.pick(file).unwrap();
    st.rpc("lr_put", &json!({"name": "nl.mzML", "fid": id}), &[])
        .unwrap();
    st.rpc("lr_index", &json!({"name": "nl.mzML"}), &[])
        .unwrap();
    let tic = |part: &str| {
        st.rpc(
            "idxopen",
            &json!({"slot": 0, "name": "nl.mzML", "pol": 0, "part": part}),
            &[],
        )
        .unwrap();
        text(
            st.rpc(
                "route",
                &json!({"slot": 0, "path": "/api/chrom", "query": "?k=0&kind=tic&level=2"}),
                &[],
            )
            .unwrap(),
        )
    };
    assert_eq!(tic(""), "{\"rt\":[1,2,3],\"y\":[10,20,30]}");
    assert_eq!(tic("NL 44"), "{\"rt\":[1,3],\"y\":[10,30]}");
    assert_eq!(tic("NL 98"), "{\"rt\":[2],\"y\":[20]}");
}

/// Registers the example, builds its index and opens it in the first slot of the page's list (1_000_001); returns the engine, the name and the keep-alive folders.
fn indexed_example() -> (State, tempfile::TempDir, &'static str) {
    let ex =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mzlab/web/esempi/FullScan-10min.mzML");
    let data = tempfile::tempdir().unwrap();
    let st = State::new();
    st.set_data_folder(data.path().join("app"));
    st.set_index_folder(data.path().join("idx")).unwrap();
    let (id, _) = st.pick(ex).unwrap();
    let name = "FullScan-10min.mzML";
    st.rpc("lr_put", &json!({"name": name, "fid": id}), &[])
        .unwrap();
    st.rpc("lr_index", &json!({"name": name}), &[]).unwrap();
    st.rpc("lr_entry", &json!({"name": name}), &[]).unwrap(); // opens the index in the first slot of the page's list
    (st, data, name)
}

fn slot_answers(st: &State) -> bool {
    matches!(st.rpc("route", &json!({"slot": 1_000_001, "path": "/api/chrom", "query": "?k=0&kind=tic&level=1"}), &[]).unwrap(), Answer::Text(t) if !t.is_empty())
}

#[test]
fn freeing_derived_indexes_closes_them_first() {
    let (st, _keep, _) = indexed_example();
    assert!(slot_answers(&st));
    st.rpc("lr_space", &json!({"free": "derived"}), &[])
        .unwrap();
    assert!(
        !slot_answers(&st),
        "the index is unmapped before its file is deleted"
    );
}

#[test]
fn a_file_changed_on_disk_loses_its_index_at_the_next_boot_even_after_another_listing() {
    let ex =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mzlab/web/esempi/FullScan-10min.mzML");
    let data = tempfile::tempdir().unwrap();
    let f = data.path().join("a.mzML");
    std::fs::copy(&ex, &f).unwrap();
    let st = State::new();
    st.set_data_folder(data.path().join("app"));
    st.set_index_folder(data.path().join("idx")).unwrap();
    let (id, _) = st.pick(f.clone()).unwrap();
    st.rpc("lr_put", &json!({"name": "a.mzML", "fid": id}), &[])
        .unwrap();
    st.rpc("lr_index", &json!({"name": "a.mzML"}), &[]).unwrap();
    let mut b = std::fs::read(&f).unwrap();
    b.extend_from_slice(b"\n");
    std::fs::write(&f, b).unwrap(); // the student writes the file again under the same name
    st.rpc("lr_space", &json!({}), &[]).unwrap(); // a listing that is not the boot
    let st2 = State::new();
    st2.set_data_folder(data.path().join("app"));
    st2.set_index_folder(data.path().join("idx")).unwrap();
    let boot = text(st2.rpc("lr_boot", &json!({}), &[]).unwrap());
    assert!(
        boot.contains("\"indexed\":false"),
        "the index of the old bytes is dropped: {boot}"
    );
    st2.rpc("lr_index", &json!({"name": "a.mzML"}), &[])
        .unwrap();
    let st3 = State::new();
    st3.set_data_folder(data.path().join("app"));
    st3.set_index_folder(data.path().join("idx")).unwrap();
    let boot = text(st3.rpc("lr_boot", &json!({}), &[]).unwrap());
    assert!(
        boot.contains("\"indexed\":true"),
        "the index built after the change is kept: {boot}"
    );
}

/// Other bytes of the same size with the date put back (a copy that keeps the date): size and date agree, the probe does not.
fn same_size_and_date(f: &Path) {
    let when = std::fs::metadata(f).unwrap().modified().unwrap();
    let mut b = std::fs::read(f).unwrap();
    b[0..5].copy_from_slice(b"<?XML");
    std::fs::write(f, b).unwrap();
    std::fs::File::options()
        .write(true)
        .open(f)
        .unwrap()
        .set_modified(when)
        .unwrap();
}

#[test]
fn a_file_replaced_with_the_same_size_and_date_loses_its_index() {
    let ex =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mzlab/web/esempi/FullScan-10min.mzML");
    let data = tempfile::tempdir().unwrap();
    let (f, g) = (data.path().join("a.mzML"), data.path().join("w.mzML"));
    std::fs::copy(&ex, &f).unwrap();
    std::fs::copy(&ex, &g).unwrap();
    let st = State::new();
    st.set_data_folder(data.path().join("app"));
    st.set_index_folder(data.path().join("idx")).unwrap();
    let (id, _) = st.pick(f.clone()).unwrap();
    st.rpc("lr_put", &json!({"name": "a.mzML", "fid": id}), &[])
        .unwrap();
    st.rpc("lr_index", &json!({"name": "a.mzML"}), &[]).unwrap();
    let (wid, _) = st.pick(g.clone()).unwrap();
    st.rpc("lr_warm", &json!({"name": "w.mzML", "fid": wid}), &[])
        .unwrap();
    same_size_and_date(&g);
    let miss = text(
        st.rpc("lr_warm_claim", &json!({"name": "w.mzML", "fid": wid}), &[])
            .unwrap(),
    );
    assert_eq!(
        miss, "{\"hit\":false}",
        "a warm index of the old bytes is not claimed"
    );
    same_size_and_date(&f);
    let st2 = State::new();
    st2.set_data_folder(data.path().join("app"));
    st2.set_index_folder(data.path().join("idx")).unwrap();
    let boot = text(st2.rpc("lr_boot", &json!({}), &[]).unwrap());
    assert!(
        boot.contains("\"indexed\":false"),
        "the index of the old bytes is dropped: {boot}"
    );
}

#[test]
fn the_reset_files_backstop_forgets_the_files_and_keeps_the_drawing() {
    // ?riparti=file → lr.reset("files"): the page sends its RESET_FILES (qqq-db.js); the full lr_clear of the cold start stays as it is (above)
    let ex =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mzlab/web/esempi/FullScan-10min.mzML");
    let data = tempfile::tempdir().unwrap();
    let st = State::new();
    st.set_data_folder(data.path().join("app"));
    st.set_index_folder(data.path().join("idx")).unwrap();
    let (id, _) = st.pick(ex.clone()).unwrap();
    let r = |op: &str, p: serde_json::Value| text(st.rpc(op, &p, &[]).unwrap());
    r("lr_put", json!({"name": "FullScan-10min.mzML", "fid": id}));
    r("lr_index", json!({"name": "FullScan-10min.mzML"}));
    r(
        "lr_kv_set",
        json!({"key": "notebook", "value": "{\"ket\":\"K\",\"session\":[\"FullScan-10min.mzML\"],\"sampleCols\":{}}"}),
    );
    r(
        "lr_kv_set",
        json!({"key": "cartella.puntata", "value": "x"}),
    );
    let doc = r#"{"schema":"molecules/1","molecules":[{"name":"Exampline","formula":"C10H15NO"}]}"#;
    r("lr_molecules_archive", json!({"mop": "write", "body": doc}));
    let drop = json!({"stores": ["files", "manifest"], "kv": ["cartella.puntata"], "notebook": ["session", "ui", "sampleCols", "sampleEx"]});
    r("lr_clear", json!({"scope": "files", "drop": drop}));
    assert_eq!(r("lr_boot", json!({})), "[]", "no file comes back");
    let kv: serde_json::Value =
        serde_json::from_str(&r("lr_kv_get", json!({"key": "notebook"}))).unwrap();
    let nb: serde_json::Value = serde_json::from_str(kv["value"].as_str().unwrap()).unwrap();
    assert_eq!(nb["ket"], "K", "the drawing stays: {nb}");
    assert!(
        nb.get("session").is_none() && nb.get("sampleCols").is_none(),
        "{nb}"
    );
    assert_eq!(
        r("lr_kv_get", json!({"key": "cartella.puntata"})),
        "{\"value\":null}"
    );
    assert!(
        r("lr_molecules_archive", json!({"mop": "read", "body": ""})).contains("Exampline"),
        "the molecules stay"
    );
    assert!(ex.exists(), "the file of the student is never touched");
}

#[test]
fn an_upload_piece_past_what_is_held_is_refused() {
    let data = tempfile::tempdir().unwrap();
    let st = State::new();
    st.set_data_folder(data.path().join("app"));
    assert_eq!(
        st.upload_chunk("big.mzML", 0, 6, None, b"abc").unwrap(),
        None,
        "the first piece of two"
    );
    assert!(
        st.upload_chunk("big.mzML", 1_000_000, 1_000_003, None, b"xyz")
            .is_err(),
        "a piece that would leave a hole"
    );
    assert!(
        st.upload_chunk("big.mzML", 3, 6, None, b"def")
            .unwrap()
            .is_some(),
        "the next piece in order closes the file"
    );
}

/// A file replaced or removed after it was opened: the routes that read it say so, the ones of the index still answer.
#[test]
fn a_file_replaced_after_it_was_opened_is_not_read_as_the_one_of_the_index() {
    let ex = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mzlab/web/esempi");
    let data = tempfile::tempdir().unwrap();
    let st = State::new();
    st.set_data_folder(data.path().join("app"));
    st.set_index_folder(data.path().join("idx")).unwrap();
    let file = data.path().join("S.mzML");
    std::fs::copy(ex.join("FullScan-10min.mzML"), &file).unwrap();
    let (id, _) = st.pick(file.clone()).unwrap();
    let r = |op: &str, p: serde_json::Value| st.rpc(op, &p, &[]).map(text);
    r("lr_put", json!({"name": "S.mzML", "fid": id})).unwrap();
    r("lr_index", json!({"name": "S.mzML"})).unwrap();
    r("idxopen", json!({"slot": 0, "name": "S.mzML"})).unwrap();
    let info = || r("fileinfo", json!({"slot": 0, "name": "S.mzML", "fid": id}));
    let scan = || r("scaninfo", json!({"slot": 0, "sid": 5, "fid": id}));
    let first = info().unwrap();
    assert!(scan().unwrap().contains("\"sid\":5"));

    // the same bytes with a new date are the same file
    std::fs::File::options()
        .write(true)
        .open(&file)
        .unwrap()
        .set_modified(std::time::UNIX_EPOCH)
        .unwrap();
    assert_eq!(info().unwrap(), first);

    let gone = |e: mzlab_core::Error| {
        assert_eq!(
            (e.key, e.to_json().contains("S.mzML")),
            ("err.file.gone", true)
        )
    };
    std::fs::remove_file(&file).unwrap();
    std::fs::copy(ex.join("FullScan-30min.mzML"), &file).unwrap();
    gone(info().unwrap_err());
    gone(scan().unwrap_err());
    std::fs::remove_file(&file).unwrap();
    gone(info().unwrap_err());
    let tic = r(
        "route",
        json!({"slot": 0, "path": "/api/chrom", "query": "level=1"}),
    )
    .unwrap();
    assert!(tic.contains("\"rt\""), "the traces of the index stay");
}
