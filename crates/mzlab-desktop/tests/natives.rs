//! A sample read as the maker wrote it (a synthetic Agilent `.D` folder): `natsamples` lists it, `lr_put` with `nat` registers it without copying the
//! members, `lr_index` builds its `.mzidx` from the reader, the routes answer, `nat2mzml` writes its mzML, and a new run of the app finds it again.
#[path = "shared/answer.rs"]
mod answer;

#[path = "../../mzlab-core/tests/agilent_synth/mod.rs"]
mod agilent_synth;

use answer::text;
use mzlab_desktop::State;
use serde_json::{json, Value};

fn state(dir: &std::path::Path) -> State {
    let st = State::new();
    st.set_data_folder(dir.join("app"));
    st.set_index_folder(dir.join("idx")).unwrap();
    st
}

/// The three compressions of the download dialog: the files differ, Uncompressed is the largest, a name it does not know is refused. Three scans are too few
/// for Numpress to win (the order Smallest < Standard is shown by the site test).
fn check_compressions(st: &State) {
    let r = |op: &str, p: Value| st.rpc(op, &p, &[]);
    let size_of = |kind: &str, pid: u32| -> u64 {
        let o: Value = serde_json::from_str(&text(
            r(
                "nat2mzml",
                json!({"name": "x", "pid": pid, "compression": kind}),
            )
            .unwrap(),
        ))
        .unwrap();
        o["size"].as_u64().unwrap()
    };
    let (standard, smallest, none) = (
        size_of("standard", 8),
        size_of("smallest", 9),
        size_of("none", 10),
    );
    assert!(
        none > standard && smallest != standard,
        "{none} {standard} {smallest}"
    );
    assert!(r(
        "nat2mzml",
        json!({"name": "x", "pid": 11, "compression": "zip"})
    )
    .is_err());
}

#[test]
fn a_native_d_is_listed_indexed_read_and_written_as_mzml() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path().join("src/x.D/AcqData");
    std::fs::create_dir_all(&d).unwrap();
    let (idx, peak) = agilent_synth::encode(&agilent_synth::sample());
    std::fs::write(d.join("MSScan.bin"), idx).unwrap();
    std::fs::write(d.join("MSPeak.bin"), peak).unwrap();
    let st = state(dir.path());
    let r = |op: &str, p: Value| st.rpc(op, &p, &[]);
    let mut members = Vec::new();
    for n in ["MSScan.bin", "MSPeak.bin"] {
        let (fid, _) = st.pick(d.join(n)).unwrap();
        members.push(json!({"name": format!("x.D/AcqData/{n}"), "fid": fid}));
    }

    let listed: Value =
        serde_json::from_str(&text(r("natsamples", json!({"members": members})).unwrap())).unwrap();
    assert_eq!(listed["samples"][0]["scans"], 4, "{listed}");

    let nat = json!({"key": "k", "c": 0, "id": 0, "centroid": false, "members": members});
    let put: Value = serde_json::from_str(&text(
        r("lr_put", json!({"name": "x", "nat": nat})).unwrap(),
    ))
    .unwrap();
    assert!(put["size"].as_u64().unwrap() > 0, "{put}");
    r("lr_index", json!({"name": "x"})).unwrap();
    let entry = text(r("lr_entry", json!({"name": "x"})).unwrap());
    assert!(entry.contains("\"nat\":true"), "{entry}");
    assert!(text(r("idxopen", json!({"slot": 0, "name": "x"})).unwrap()).contains("\"scans\":4"));
    let tic = text(
        r(
            "route",
            json!({"slot": 0, "path": "/api/chrom", "query": "?k=0&kind=tic&level=1"}),
        )
        .unwrap(),
    );
    assert!(tic.starts_with("{\"rt\":["), "{tic}");

    let out: Value = serde_json::from_str(&text(
        r("nat2mzml", json!({"name": "x", "pid": 7})).unwrap(),
    ))
    .unwrap();
    assert!(out["size"].as_u64().unwrap() > 500, "{out}");
    check_compressions(&st);

    let st2 = state(dir.path()); // a new run of the app on the same folders
    let boot = text(st2.rpc("lr_boot", &json!({}), &[]).unwrap());
    assert!(
        boot.contains("\"nat\":true") && boot.contains("\"indexed\":true"),
        "{boot}"
    );
    assert!(text(
        st2.rpc("idxopen", &json!({"slot": 0, "name": "x"}), &[])
            .unwrap()
    )
    .contains("\"scans\":4"));
    st2.rpc("lr_remove", &json!({"name": "x"}), &[]).unwrap();
    assert!(
        d.join("MSScan.bin").exists(),
        "the files of the student are never touched"
    );
}

/// The same dataset given again (`natsame`): its sample once it has an index, picked anew from the same files (also in a new run); nothing before the index, for other
/// members or once a member changed (the page then reads it again, as the site does).
#[test]
fn the_same_native_dataset_given_again_is_recognised() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path().join("src/x.D/AcqData");
    std::fs::create_dir_all(&d).unwrap();
    let (idx, peak) = agilent_synth::encode(&agilent_synth::sample());
    std::fs::write(d.join("MSScan.bin"), idx).unwrap();
    std::fs::write(d.join("MSPeak.bin"), &peak).unwrap();
    let st = state(dir.path());
    let r = |op: &str, p: Value| st.rpc(op, &p, &[]);
    let pick = || -> Vec<Value> {
        ["MSScan.bin", "MSPeak.bin"]
            .iter()
            .map(|n| json!({"name": format!("x.D/AcqData/{n}"), "fid": st.pick(d.join(n)).unwrap().0}))
            .collect()
    };
    let same = |members: Vec<Value>| -> Value {
        serde_json::from_str(&text(
            r("natsame", json!({"members": members, "names": ["x", "y"]})).unwrap(),
        ))
        .unwrap()
    };
    let nat = json!({"key": "k", "c": 0, "id": 0, "centroid": false, "members": pick()});
    r("lr_put", json!({"name": "x", "nat": nat})).unwrap();
    assert_eq!(same(pick())["names"], json!([]), "no index yet");
    r("lr_index", json!({"name": "x"})).unwrap();
    assert_eq!(
        same(pick())["names"],
        json!(["x"]),
        "the same files picked again"
    );
    assert_eq!(
        same(pick()[..1].to_vec())["names"],
        json!([]),
        "a part of the members"
    );
    let st2 = state(dir.path()); // a new run of the app on the same folders
    let members: Vec<Value> = ["MSScan.bin", "MSPeak.bin"]
        .iter()
        .map(|n| json!({"name": format!("x.D/AcqData/{n}"), "fid": st2.pick(d.join(n)).unwrap().0}))
        .collect();
    let again = text(
        st2.rpc("natsame", &json!({"members": members, "names": ["x"]}), &[])
            .unwrap(),
    );
    assert_eq!(again, r#"{"names":["x"]}"#, "a new run of the app");
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(d.join("MSPeak.bin"), [peak.as_slice(), &[0u8]].concat()).unwrap();
    assert_eq!(same(pick())["names"], json!([]), "a member changed");
}
