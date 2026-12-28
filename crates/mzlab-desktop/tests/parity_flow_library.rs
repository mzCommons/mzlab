//! `flow/library-revision` of the app gives the text of the engine the `.wasm` calls, and `flow report --lib` of the CLI gives the same document (see its own tests).
use std::path::{Path, PathBuf};

use mzlab_core::budget::sha256_hex;
use mzlab_core::zip::pack;
use mzlab_desktop::{rpc::Answer, State};
use mzlab_feat::flow_reports::search::revise_packed;
use mzlab_lib::flowmatch::{match_text_set, MatchJob};
use serde_json::{json, Value};

fn spectrum(field: &str, name: &str) -> String {
    format!("BEGIN IONS\n{field}={name}\nPEPMASS=300.1\nCHARGE=1+\nIONMODE=Positive\n50.5 100\n80.5 60\nEND IONS\n")
}

#[test]
fn the_route_gives_the_text_of_the_engine() {
    let query = spectrum("ACCESSION", "1");
    let old = spectrum("NAME", "Alpha");
    let new = old.clone() + &spectrum("NAME", "Twin");
    let job = MatchJob {
        step: "table.match",
        algorithm: None,
        params: &[("top_n".to_string(), mzlab_core::json::Value::Num(5.0))],
    };
    let hits = match_text_set(
        &job,
        ("rows.mgf", query.as_bytes()),
        &[("lib.mgf", old.as_bytes())],
    )
    .unwrap();
    let entity = |ty: &str, text: &str| json!({"type":ty,"sha256":sha256_hex(text.as_bytes()),"bytes":text.len(),"label":"x"});
    let prov = json!({"schema":"prov/1","agent":{"name":"mzLab","version":env!("CARGO_PKG_VERSION")},
        "entity":{"file:lib.mgf":entity("library", &old),"tm.hits":entity("candidates", &hits)},
        "activity":{"tm":{"step":"table.match@1","params":{"top_n":5},"used":["file:lib.mgf"],"generated":["tm.hits"]}}})
    .to_string();
    let attrib =
        json!({"schema":"attrib/1","rows":[{"id":1,"row_uid":"u","evidence":"e"}]}).to_string();
    let body = pack(&[
        ("prov.json", prov.as_bytes()),
        ("attrib.json", attrib.as_bytes()),
        ("run/tm.json", hits.as_bytes()),
        ("rows.mgf", query.as_bytes()),
        ("new/new.mgf", new.as_bytes()),
    ]);

    let state = State::new();
    let Answer::Text(text) = state
        .rpc("flow/library-revision", &json!({}), &body)
        .unwrap()
    else {
        panic!("expected a document");
    };
    assert_eq!(text, revise_packed(&body).unwrap());
    let doc: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(doc["search"]["baseline"], "archived");
    assert_eq!(doc["rows"][0]["comparison"]["newly_ambiguous"], true);
    assert!(state
        .rpc("flow/library-revision", &json!({}), b"bad")
        .is_err());
}

fn cli(args: &[&str]) -> Vec<u8> {
    let all: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    let o = mzlab_cli::execute(&all);
    assert_eq!(o.code, 0, "{args:?}: {}", o.stderr);
    o.stdout
}

fn parts(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let files: Vec<_> = files.iter().map(|f| (f.0.as_str(), &f.1[..])).collect();
    pack(&files)
}

/// A batch of one example file with a library, run by the app; the folder of its group.
fn batch(st: &State, root: &Path) -> PathBuf {
    st.set_data_folder(root.join("app"));
    st.set_flow_folder(root.join("flow"));
    let name = "HRMS-0min.mzML";
    let demo = concat!(env!("CARGO_MANIFEST_DIR"), "/../../mzlab/web/esempi/");
    let raw = root.join(name);
    std::fs::copy(format!("{demo}{name}"), &raw).unwrap();
    let info = cli(&["file", "info", raw.to_str().unwrap(), "--json"]);
    let f = mzlab_core::flow::facts_of_info(name, "mzml", None, &info).unwrap();
    let (id, _) = st.pick(raw).unwrap();
    st.rpc("lr_put", &json!({ "name": name, "fid": id }), &[])
        .unwrap();
    let library = spectrum("NAME", "Alpha");
    let library =
        json!({ "name": "lib.mgf", "sha256": sha256_hex(library.as_bytes()), "text": library });
    let facts = json!({ "name": f.name, "sha256": "", "bytes": -1, "kind": f.kind, "acquisition": f.acquisition, "resolution": f.resolution,
        "polarity": f.polarity, "lc": f.lc, "windows_ok": f.windows_ok, "acquired": f.acquired, "samples": f.samples, "sample": f.sample, "functions": f.functions });
    let request = json!({ "files": [facts], "preset": "auto", "sets": [], "libraries": [library] });
    st.rpc("flow/batch/start", &request, &[]).unwrap();

    root.join("flow/batch/g1")
}

/// The page of the app asks for the spectra of a finished batch (`flow/library-rows`) and gives them to the engine: the document is the one of
/// `flow report --lib` on the same run folder.
#[test]
fn the_app_makes_the_spectra_of_a_batch_again() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let st = State::new();
    let group = batch(&st, root);
    let mut files = vec![(
        "run/samples.json".to_string(),
        std::fs::read(group.join("samples.json")).unwrap(),
    )];
    for e in std::fs::read_dir(group.join("run")).unwrap().flatten() {
        let name = e.file_name().into_string().unwrap();
        if name.ends_with(".json") || name.ends_with(".mzfeat") {
            files.push((format!("run/{name}"), std::fs::read(e.path()).unwrap()));
        }
    }
    let prov = files.iter().find(|f| f.0 == "run/prov.json").unwrap();
    files.push(("prov.json".into(), prov.1.clone()));
    let body = parts(&files);
    let needs = mzlab_feat::flow_reports::search::needs_packed(&body).unwrap();
    let needs: Value = serde_json::from_str(&needs).unwrap();
    let search = &needs["searches"][0];
    let step = search["instance"].as_str().unwrap();
    let ask = |step: &str| {
        let q = format!("step={step}");
        mzlab_desktop::protocol::handle_body(&st, "flow/library-rows", &q, &body)
    };
    let rows = ask(step);
    assert_eq!(rows.status, 200);
    let mgf = String::from_utf8_lossy(&rows.body);
    assert!(mgf.contains("BEGIN IONS"), "no spectrum");
    assert!(ask("other").body.is_empty(), "no such search");

    let table = group
        .join("run")
        .join(search["rows"]["table"].as_str().unwrap());
    let samples = group.join("samples.json");
    let attrib = cli(&[
        "table",
        "attrib",
        table.to_str().unwrap(),
        "--samples",
        samples.to_str().unwrap(),
        "--json",
    ]);
    let new = spectrum("NAME", "Beta");
    std::fs::write(root.join("new.mgf"), &new).unwrap();
    files.push(("attrib.json".into(), attrib));
    files.push(("rows.mgf".into(), rows.body));
    files.push(("new/new.mgf".into(), new.into_bytes()));
    let got = revise_packed(&parts(&files)).unwrap();
    let new = root.join("new.mgf");
    let run = group.join("run");
    let want = cli(&[
        "flow",
        "report",
        run.to_str().unwrap(),
        "--lib",
        new.to_str().unwrap(),
    ]);
    let want: Value = serde_json::from_slice(&want).unwrap();
    let got: Value = serde_json::from_str(&got).unwrap();
    assert_eq!(got["search"], want["search"]);
    assert_eq!(got["profile"], want["profile"]);
    assert_eq!(
        got["rows"].as_array().map(Vec::len),
        want["rows"].as_array().map(Vec::len)
    );
}
