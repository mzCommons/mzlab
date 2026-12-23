//! The detector delay applied at conversion: the app's `flow/run` with `convert.mzml` and `dad_delay` writes the bytes of `mzlab-cli file convert
//! --dad-delay` (the site's `to_mzml_with` is compared with the CLI in `tests/test_dad_delay_convert.py`), and without the parameter the file of a plan
//! that never had it. Synthetic pair `daddelay` of `tools/wiff_dad_mrm.py` (MS peaks 0.15 min after the UV ones).
//! «Download .mzML» (`nat2mzml`) writes the whole indexed file of `file convert`.
use mzlab_desktop::rpc::Answer;
use mzlab_desktop::State;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn pair(dir: &Path) -> PathBuf {
    let ok = std::process::Command::new("python3")
        .arg("-I")
        .arg(root().join("tools/wiff_dad_mrm.py"))
        .arg(dir)
        .output()
        .expect("python3 writes the synthetic pair");
    assert!(
        ok.status.success(),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );
    dir.join("daddelay.wiff")
}

/// The mzML the app's Flow writes for the plan with `params`; the `.wiff.scan` is an input too, so the staging folder links it beside its `.wiff`.
fn app(st: &State, params: &str) -> Vec<u8> {
    let plan = format!(
        r#"{{"format":"mzflow/2","inputs":[{{"name":"daddelay.wiff","type":"raw"}},{{"name":"daddelay.wiff.scan","type":"raw"}}],"steps":[
        {{"id":"c","step":"convert.mzml@1","in":{{"raw":"file:daddelay.wiff"}},"params":{params}}}]}}"#
    );
    let out = match st.rpc("flow/run", &json!({ "plan": plan }), &[]).unwrap() {
        Answer::Text(t) => t,
        Answer::Bytes(_) => panic!("bytes"),
    };
    let v: Value = serde_json::from_str(&out).unwrap();
    let dir = Path::new(v["dir"].as_str().unwrap());
    let f = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .find(|p| p.extension().is_some_and(|x| x == "mzML"))
        .unwrap_or_else(|| panic!("no mzML in {}: {out}", dir.display()));
    std::fs::read(f).unwrap()
}

/// The mzML `file convert` writes with `opts`.
fn cli(src: &Path, out: &Path, opts: &[&str]) -> Vec<u8> {
    let mut args: Vec<String> = ["file", "convert"].iter().map(|s| s.to_string()).collect();
    args.push(src.to_string_lossy().into_owned());
    args.extend([
        "--out".to_string(),
        out.to_string_lossy().into_owned(),
        "--workers".into(),
        "1".into(),
    ]);
    args.extend(opts.iter().map(|s| s.to_string()));
    let o = mzlab_cli::execute(&args);
    assert_eq!(o.code, 0, "{args:?}: {}", o.stderr);
    std::fs::read(out.join("daddelay.mzML")).unwrap()
}

#[test]
fn the_app_flow_writes_the_bytes_of_the_cli_with_and_without_the_delay() {
    let dir = tempfile::tempdir().unwrap();
    let src = pair(&dir.path().join("ref"));
    let st = State::new();
    st.set_data_folder(dir.path().join("app"));
    st.set_flow_folder(dir.path().join("flow"));
    for n in ["daddelay.wiff", "daddelay.wiff.scan"] {
        let (id, _) = st.pick(src.with_file_name(n)).unwrap();
        st.rpc("lr_put", &json!({ "name": n, "fid": id }), &[])
            .unwrap();
    }
    let cases: [(&str, &[&str]); 3] = [
        (r#"{"dad_delay":"auto"}"#, &["--dad-delay", "auto"]),
        (
            r#"{"dad_delay":"-0.05","dad":true}"#,
            &["--dad-delay", "-0.05", "--set", "conv.dad=true"],
        ),
        ("{}", &[]),
    ];
    for (k, (params, opts)) in cases.iter().enumerate() {
        let a = app(&st, params);
        let c = cli(&src, &dir.path().join(format!("cli{k}")), opts);
        assert!(a == c, "{params}: the app and the CLI differ");
        let text = String::from_utf8_lossy(&c);
        assert_eq!(
            text.contains("mzLab dad delay"),
            !opts.is_empty(),
            "{params}"
        );
    }
    let auto = String::from_utf8(cli(
        &src,
        &dir.path().join("auto"),
        &["--dad-delay", "auto"],
    ))
    .unwrap();
    assert!(
        auto.contains("&quot;source&quot;:&quot;auto&quot;"),
        "the estimate has a peak behind it"
    );
}

/// The mzML «Download .mzML» (`nat2mzml`) writes for the sample of the pair read in place, with `dad_delay` when given, and its answer.
fn download(st: &State, pid: u32, delay: Option<&str>) -> (Vec<u8>, Value) {
    let mut p = json!({ "name": "nat", "pid": pid });
    if let Some(d) = delay {
        p["dad_delay"] = json!(d);
    }
    let a: Value = match st.rpc("nat2mzml", &p, &[]).unwrap() {
        Answer::Text(t) => serde_json::from_str(&t).unwrap(),
        Answer::Bytes(_) => panic!("bytes"),
    };
    let path = std::env::temp_dir().join(format!("mzlab-{}-n{pid}.mzML", std::process::id()));
    (std::fs::read(path).unwrap(), a)
}

#[test]
fn the_download_of_the_app_is_the_indexed_file_of_the_cli_with_and_without_the_delay() {
    let dir = tempfile::tempdir().unwrap();
    let src = pair(&dir.path().join("ref"));
    let st = State::new();
    st.set_data_folder(dir.path().join("app"));
    st.set_index_folder(dir.path().join("idx")).unwrap();
    let mut members = Vec::new();
    for n in ["daddelay.wiff", "daddelay.wiff.scan"] {
        let (fid, _) = st.pick(src.with_file_name(n)).unwrap();
        members.push(json!({ "name": n, "fid": fid }));
    }
    let nat = json!({ "key": "k", "c": 0, "id": 0, "centroid": false, "members": members });
    st.rpc("lr_put", &json!({ "name": "nat", "nat": nat }), &[])
        .unwrap();
    let (off, ans) = download(&st, 40, None);
    assert!(ans.get("dad_delay").is_none(), "off: no evidence, {ans}");
    assert!(!String::from_utf8_lossy(&off).contains("mzLab dad delay"));
    let (empty, _) = download(&st, 41, Some(""));
    assert!(empty == off, "an empty delay is off: the same bytes");
    let cases: [(&str, &str); 2] = [("auto", "auto"), ("-0.05", "given")];
    for (k, (delay, source)) in cases.iter().enumerate() {
        let (a, ans) = download(&st, 42 + k as u32, Some(delay));
        let c = cli(
            &src,
            &dir.path().join(format!("dl{k}")),
            &["--dad-delay", delay],
        );
        assert!(a == c, "{delay}: the app's mzML differs from the CLI's");
        assert_eq!(ans["dad_delay"]["source"], *source, "{ans}");
    }
    // the UV spectra of the diode array, when they are asked for
    let uv = json!({ "name": "nat", "pid": 46, "dad": true });
    st.rpc("nat2mzml", &uv, &[]).unwrap();
    let a =
        std::fs::read(std::env::temp_dir().join(format!("mzlab-{}-n46.mzML", std::process::id())))
            .unwrap();
    let opts = ["--set", "conv.dad=true"];
    assert!(a == cli(&src, &dir.path().join("dluv"), &opts));
    assert!(a.len() > off.len() && String::from_utf8_lossy(&a).contains("MS:1000804"));
    // the whole file, `indexedmzML` wrapper (offsets and checksum) included
    assert!(off == cli(&src, &dir.path().join("dloff"), &[]));
    assert!(String::from_utf8_lossy(&off).contains("<indexedmzML "));
    let bad = st.rpc(
        "nat2mzml",
        &json!({ "name": "nat", "pid": 45, "dad_delay": "soon" }),
        &[],
    );
    assert_eq!(bad.err().map(|e| e.key), Some("err.conv.dadDelay"));
}
