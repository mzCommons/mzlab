use super::{json, Answer, Command, Path, State, Value};

fn cli(args: &[&str]) -> String {
    let args: Vec<_> = args.iter().map(|s| s.to_string()).collect();
    let out = mzlab_cli::execute(&args);
    assert_eq!(out.code, 0, "{}", out.stderr);
    String::from_utf8(out.stdout).unwrap().trim_end().to_owned()
}

fn check(path: &Path) {
    let dir = tempfile::tempdir().unwrap();
    let st = State::new();
    st.set_data_folder(dir.path().join("app"));
    st.set_index_folder(dir.path().join("idx")).unwrap();
    let name = path.file_name().unwrap().to_str().unwrap();
    let fid = if path.is_dir() {
        let mut members = Vec::new();
        for part in ["analysis.tdf", "analysis.tdf_bin"] {
            let (fid, _) = st.pick(path.join(part)).unwrap();
            members.push(json!({"name":format!("{name}/{part}"),"fid":fid}));
        }
        let nat = json!({"key":name,"c":0,"id":0,"centroid":false,"members":members});
        st.rpc("lr_put", &json!({"name":name,"nat":nat}), &[])
            .unwrap();
        st.rpc("lr_index", &json!({"name":name}), &[]).unwrap();
        0
    } else {
        let (fid, _) = st.pick(path.to_owned()).unwrap();
        for op in ["lr_put", "lr_index"] {
            st.rpc(op, &json!({"name":name,"fid":fid}), &[]).unwrap();
        }
        fid
    };

    st.rpc("idxopen", &json!({"slot":0,"name":name}), &[])
        .unwrap();

    let compare = |extra: &str, flags: &[&str]| -> Value {
        let query = format!("?k=0&level=2&rt0=0&rt1=0.02{extra}");
        let Answer::Text(text) = st
            .rpc("mobility", &json!({"slot":0,"fid":fid,"query":query}), &[])
            .unwrap()
        else {
            panic!("expected JSON")
        };
        let mut args = vec![
            "trace",
            "mobility",
            path.to_str().unwrap(),
            "--ms-level",
            "2",
            "--polarity",
            "+",
            "--rt",
            "0,0.02",
        ];
        args.extend_from_slice(flags);
        assert!(text == cli(&args), "app and CLI differ for {name} {extra}");
        serde_json::from_str(&text).unwrap()
    };
    let map = compare("", &[]);
    let mob = map["mob"].as_array().unwrap();
    assert!(mob.len() > 1);
    let (lo, hi) = (&mob[0], &mob[mob.len() / 2]);
    let (left, right) = (&map["mz0"], &map["mz1"]);
    let spectrum = compare(
        &format!("&of=spectrum&mob0={lo}&mob1={hi}&mz0={left}&mz1={right}"),
        &[
            "--band",
            &format!("{lo},{hi}"),
            "--mz-range",
            &format!("{left},{right}"),
        ],
    );
    assert!(!spectrum["mz"].as_array().unwrap().is_empty());
}

#[test]
fn ms2_map_and_band_match_cli_before_and_after_conversion() {
    let dir = tempfile::tempdir().unwrap();
    let raw = dir.path().join("dia.d");
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests_e2e/dia_fixture.py");
    assert!(
        Command::new(if cfg!(windows) { "python" } else { "python3" })
            .arg(script)
            .arg(&raw)
            .status()
            .unwrap()
            .success()
    );
    cli(&[
        "file",
        "convert",
        raw.to_str().unwrap(),
        "--out",
        dir.path().to_str().unwrap(),
    ]);
    let converted = dir.path().join("converted.mzML");
    std::fs::rename(dir.path().join("dia.mzML"), &converted).unwrap();
    check(&raw);
    check(&converted);
}
