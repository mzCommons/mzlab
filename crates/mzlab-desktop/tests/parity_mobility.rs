//! `api/mobility` (`mobility_map`) gives the same text in the app (`rpc.rs` op `mobility`) and in the lazy `.wasm` `mobility` (`tests/rotte_wasm_node.js`,
//! `MZLAB_WASM_PKG`, run by `tests/test_parita_rotte_app.py`), on an invented run with a mobility array: map, region, mobilogram, a time between two scans,
//! bad values; and the errors of a run without mobility.
use base64::Engine;
use mzlab_desktop::rpc::Answer;
use mzlab_desktop::State;
use serde_json::{json, Value};
use std::fmt::Write;
use std::path::Path;
use std::process::Command;

const QUERIES: [&str; 18] = [
    "",
    "&rt0=0.02&rt1=0.05&mz0=299&mz1=302&nmz=40&nmob=7",
    "&mz=300.1&ppm=30",
    "&mz=450.2&tol=0.01&rt0=0.04&rt1=0.04",
    "&mz=300.1&ppm=30&z=-2&gas=Ar&temp=298.15",
    "&mz=300.1&z=0",
    "&mz=700",
    "&nmz=0",
    "&mz=-1",
    "&level=2",
    "&ions=[[7,300.1,0,0.05,2],[3,450.2,0.03,0.03,0],[9,700,0,1,1]]&gas=N2",
    "&ions=[[7,300.1]]",
    "&ions=[[7,300.1,0,0.05,2],[3,450.2,0,0.1,0]]&tops=1&valley=0.9&top=0.05",
    "&ions=[[64,300.1,0,0.1,2],[65,300.1,0,0.1,2,null,1.05],[66,300.1,0,0.1,2,1.05,null]]&area=1",
    "&ions=[[7,300.1,0,0.05,2]]&tops=1&valley=2",
    "&of=trace&mz=300.1&ppm=30&mob0=0.9&mob1=1.1",
    "&of=spectrum&mob0=0.9&mob1=1.1&rt0=0.02&rt1=0.05",
    "&of=none",
];

fn array(cv: &str, v: &[f64]) -> String {
    let bytes: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
    let text = base64::engine::general_purpose::STANDARD.encode(bytes);
    format!("<binaryDataArray encodedLength=\"{}\"><cvParam cvRef=\"MS\" accession=\"MS:1000523\" name=\"64-bit float\"/><cvParam cvRef=\"MS\" accession=\"MS:1000576\" name=\"no compression\"/><cvParam cvRef=\"MS\" {cv}/><binary>{text}</binary></binaryDataArray>", text.len())
}

/// Six MS1 scans, two ions, twenty steps of the ramp.
fn run(mobility: bool) -> String {
    let mut spectra = String::new();
    for s in 0..6 {
        let (mut mz, mut y, mut mob) = (Vec::new(), Vec::new(), Vec::new());
        for (m, at) in [(300.1, 6 + s), (450.2, 14)] {
            for step in 0..20 {
                mz.push(m);
                y.push(1000.0 / f64::from(1 + (step - at) * (step - at)));
                mob.push(0.8 + 0.03 * f64::from(step));
            }
        }
        let (n, third) = match mobility {
            true => (
                3,
                array(
                    "accession=\"MS:1003008\" name=\"raw inverse reduced ion mobility array\"",
                    &mob,
                ),
            ),
            false => (2, String::new()),
        };
        let _ = write!(spectra, "<spectrum index=\"{s}\" id=\"scan={}\" defaultArrayLength=\"40\"><cvParam cvRef=\"MS\" accession=\"MS:1000511\" name=\"ms level\" value=\"1\"/><cvParam cvRef=\"MS\" accession=\"MS:1000130\" name=\"positive scan\"/><cvParam cvRef=\"MS\" accession=\"MS:1000127\" name=\"centroid spectrum\"/><scanList count=\"1\"><scan><cvParam cvRef=\"MS\" accession=\"MS:1000016\" name=\"scan start time\" value=\"{}\" unitCvRef=\"UO\" unitAccession=\"UO:0000031\" unitName=\"minute\"/></scan></scanList><binaryDataArrayList count=\"{n}\">{}{}{third}</binaryDataArrayList></spectrum>",
            s + 1, 0.015 * f64::from(s), array("accession=\"MS:1000514\" name=\"m/z array\"", &mz), array("accession=\"MS:1000515\" name=\"intensity array\"", &y));
    }
    format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<mzML xmlns=\"http://psi.hupo.org/ms/mzml\" version=\"1.1.0\"><cvList count=\"1\"><cv id=\"MS\" fullName=\"PSI-MS\" version=\"4.1.0\" URI=\"x\"/></cvList><run id=\"r\"><spectrumList count=\"6\" defaultDataProcessingRef=\"d\">{spectra}</spectrumList></run></mzML>")
}

#[test]
fn the_mobility_is_the_same_in_the_app_and_in_the_wasm() {
    let Ok(pkg) = std::env::var("MZLAB_WASM_PKG") else {
        return;
    };
    let seen = same(&pkg, true);
    let map: Value = serde_json::from_str(seen[1]["s"].as_str().unwrap()).unwrap();
    assert_eq!(
        (map["schema"].as_str(), map["nmob"].as_i64()),
        (Some("mobility-map/1"), Some(20))
    );
    let none = same(&pkg, false);
    assert!(
        none[1]["e"].as_str().unwrap().contains("err.mobility.none"),
        "{}",
        none[1]
    );
}

/// The answers of the module, each checked against the app.
fn same(pkg: &str, mobility: bool) -> Vec<Value> {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("ims.mzML");
    std::fs::write(&file, run(mobility)).unwrap();
    let st = State::new();
    st.set_data_folder(dir.path().join("app"));
    st.set_index_folder(dir.path().join("idx")).unwrap();
    let (fid, _) = st.pick(file.clone()).unwrap();
    for op in ["lr_put", "lr_index"] {
        st.rpc(op, &json!({"name": "ims.mzML", "fid": fid}), &[])
            .unwrap();
    }
    let mut plan = vec![json!({"op": "idxopen", "slot": 0, "name": "ims.mzML"})];
    for q in QUERIES {
        plan.push(json!({"op": "mobility", "slot": 0, "query": format!("?k=0&level=1{q}")}));
    }
    let plan_file = dir.path().join("plan.json");
    std::fs::write(&plan_file, serde_json::to_string(&plan).unwrap()).unwrap();
    let idx = dir.path().join("idx").join("ims.mzML.mzidx");
    let out = Command::new("node")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/rotte_wasm_node.js"))
        .args([Path::new(pkg), &idx, &file, &plan_file])
        .output()
        .expect("node runs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let wasm: Vec<Value> = serde_json::from_slice(&out.stdout).unwrap();
    for (k, (step, w)) in plan.iter().zip(&wasm).enumerate() {
        let mut p = step.clone();
        p["fid"] = json!(fid);
        match st.rpc(step["op"].as_str().unwrap(), &p, &[]) {
            Ok(Answer::Text(t)) => {
                assert_eq!(w["s"].as_str(), Some(t.as_str()), "step {k}: {step}")
            }
            Ok(Answer::Bytes(_)) => panic!("bytes"),
            // the same key in both: the wasm's error is the JSON `{error_key, params}`
            Err(e) => assert!(
                w["e"]
                    .as_str()
                    .unwrap_or("")
                    .contains(&format!("\"{}\"", e.key)),
                "step {k}: {w}"
            ),
        }
    }
    wasm
}

#[path = "parity_mobility/dia.rs"]
mod dia;
