//! The correction of a Waters function in the app (ops `lr_functions`, `lr_functions_set`, `rpc_functions.rs`): the same index bytes and the same `functions/1` as
//! `mzlab-cli`, and the automatic index byte for byte when the correction is taken back. The wasm leg is `tests/test_functions_wasm.py`.
use mzlab_desktop::rpc::Answer;
use mzlab_desktop::State;
use serde_json::{json, Value};

#[path = "../../mzlab-core/src/scantable/waters_fixture.rs"]
mod fixture;

fn text(st: &State, op: &str, p: Value) -> String {
    match st.rpc(op, &p, &[]).unwrap() {
        Answer::Text(t) => t,
        Answer::Bytes(_) => panic!("bytes"),
    }
}

fn cli(args: &[&str]) -> String {
    let o = mzlab_cli::execute(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    assert_eq!(o.code, 0, "{}", o.stderr);
    String::from_utf8(o.stdout).unwrap()
}

#[test]
fn the_app_reads_a_function_as_the_user_says_like_the_cli() {
    let data = tempfile::tempdir().unwrap();
    let file = data.path().join("lock.mzML");
    let lock = fixture::Waters {
        surveys: 60,
        every: 20,
        step: 0.013,
        energy: Some(6.0),
        reference: true,
        declared: false,
    };
    std::fs::write(&file, lock.mzml()).unwrap();
    let path = file.to_string_lossy().into_owned();
    let st = State::new();
    st.set_data_folder(data.path().join("app"));
    st.set_index_folder(data.path().join("idx")).unwrap();
    let (id, _) = st.pick(file).unwrap();
    text(&st, "lr_put", json!({"name": "lock.mzML", "fid": id}));
    text(&st, "lr_index", json!({"name": "lock.mzML"}));
    let index = data.path().join("idx/lock.mzML.mzidx");
    let auto = std::fs::read(&index).unwrap();
    assert_eq!(
        text(&st, "lr_functions", json!({"name": "lock.mzML"})) + "\n",
        cli(&["file", "functions", &path])
    );

    let set = json!({"name": "lock.mzML", "set": "2=ms2"});
    assert_eq!(
        text(&st, "lr_functions_set", set) + "\n",
        cli(&["file", "functions", &path, "--function", "2=ms2"])
    );
    let copy = data.path().join("copy.mzidx");
    std::fs::write(&copy, &auto).unwrap();
    let mut f = std::fs::File::options()
        .read(true)
        .write(true)
        .open(&copy)
        .unwrap();
    let new = mzlab_core::functions::apply(
        &mut f,
        auto.len() as u64,
        &mzlab_core::functions::parse("2=ms2").unwrap(),
    )
    .unwrap();
    f.set_len(new).unwrap();
    let want = std::fs::read(&copy).unwrap();
    assert!(
        std::fs::read(&index).unwrap() == want,
        "the index of the app is not that of the engine"
    );
    let items = text(&st, "lr_items", json!({"name": "lock.mzML", "sample": {}}));
    assert!(
        items.contains("lock.mzML#MS2") && items.contains("\"functions\":\"2=ms2\""),
        "{items}"
    );

    text(
        &st,
        "lr_functions_set",
        json!({"name": "lock.mzML", "set": ""}),
    );
    assert!(
        std::fs::read(&index).unwrap() == auto,
        "the automatic index is not back"
    );
    let Err(e) = st.rpc(
        "lr_functions_set",
        &json!({"name": "lock.mzML", "set": "9=ms2"}),
        &[],
    ) else {
        panic!("a function that is not there must fail")
    };
    assert_eq!(e.key, "err.function.unknown");
    assert!(std::fs::read(&index).unwrap() == auto);
}

#[test]
fn a_lock_mass_written_as_ms1_is_corrected_like_the_cli() {
    let data = tempfile::tempdir().unwrap();
    let file = data.path().join("six.mzML");
    let six = fixture::Waters {
        surveys: 300,
        every: 20,
        step: 0.013,
        energy: Some(6.0),
        reference: true,
        declared: false,
    };
    std::fs::write(&file, six.six_functions()).unwrap();
    let path = file.to_string_lossy().into_owned();
    let st = State::new();
    st.set_data_folder(data.path().join("app"));
    st.set_index_folder(data.path().join("idx")).unwrap();
    let (id, _) = st.pick(file).unwrap();
    text(&st, "lr_put", json!({"name": "six.mzML", "fid": id}));
    text(&st, "lr_index", json!({"name": "six.mzML"}));
    let set = json!({"name": "six.mzML", "set": "6=ms1"});
    let app = text(&st, "lr_functions_set", set);
    assert!(app.contains("\"read\":\"ms1\",\"by_user\":true"), "{app}");
    assert_eq!(
        app + "\n",
        cli(&["file", "functions", &path, "--function", "6=ms1"])
    );
}
