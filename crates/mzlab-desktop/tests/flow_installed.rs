//! A plan with installed libraries in the app (FLOW-LIBSET-DESKTOP, #6284): the page sends `installed:ID`, the app reads the file of the Libraries folder. The candidates are
//! the bytes of `flow run` on the same files, `prov/1` lists the libraries, and a changed or missing file is refused by its name. Every spectrum is invented here.
use std::path::Path;

use mzlab_core::budget::sha256_hex;
use mzlab_desktop::rpc::Answer;
use mzlab_desktop::State;
use mzlab_lib::build::{build_in_memory, BuildOpts};
use mzlab_lib::spec::{Meta, Spectrum};
use serde_json::{json, Value};

const SHARED: [(f64, f64); 5] = [
    (60.05, 900.0),
    (71.1, 400.0),
    (83.2, 700.0),
    (95.15, 300.0),
    (110.3, 1000.0),
];
const OTHER: [(f64, f64); 4] = [
    (55.1, 500.0),
    (77.3, 900.0),
    (89.15, 350.0),
    (130.2, 1000.0),
];

fn entry(name: &str, key: &str, prec: f64, peaks: &[(f64, f64)]) -> Spectrum {
    Spectrum {
        prec,
        pol: 1,
        rt: None,
        ri: None,
        ei: false,
        mz: peaks.iter().map(|p| p.0).collect(),
        it: peaks.iter().map(|p| p.1).collect(),
        meta: Meta {
            name: name.into(),
            inchikey: format!("{key}-UHFFFAOYSA-N"),
            ..Default::default()
        },
    }
}

fn library(spectra: &[Spectrum]) -> Vec<u8> {
    build_in_memory(spectra, BuildOpts::default()).unwrap().0
}

fn text(a: Answer) -> String {
    match a {
        Answer::Text(t) => t,
        Answer::Bytes(_) => panic!("bytes"),
    }
}

struct Bench {
    tmp: tempfile::TempDir,
    st: State,
    plan: String,
    files: Value,
}

/// Two libraries with one spectrum in common, installed as the app keeps them: a package, and the index of a source.
fn bench() -> Bench {
    let tmp = tempfile::tempdir().unwrap();
    let libs = tmp.path().join("libs");
    std::fs::create_dir_all(libs.join(".mzlab")).unwrap();
    let one = library(&[entry("alpha", "AAAAAAAAAAAAAA", 250.1, &SHARED)]);
    let two = library(&[
        entry("alpha again", "AAAAAAAAAAAAAA", 250.1, &SHARED),
        entry("beta", "BBBBBBBBBBBBBB", 280.3, &OTHER),
    ]);
    std::fs::write(libs.join("one.mzlib"), &one).unwrap();
    std::fs::write(libs.join(".mzlab/two.msp.mzlib"), &two).unwrap();
    let mut mgf = String::new();
    for (title, prec, peaks) in [("q1", 250.1, &SHARED[..]), ("q2", 280.3, &OTHER[..])] {
        mgf += &format!("BEGIN IONS\nTITLE={title}\nPEPMASS={prec}\nCHARGE=1+\n");
        for (m, i) in peaks {
            mgf += &format!("{m} {i}\n");
        }
        mgf += "END IONS\n";
    }
    let plan = json!({ "format": "mzflow/2",
        "inputs": [
            { "name": "q.mgf", "type": "spectra" },
            { "name": "one.mzlib", "sha256": sha256_hex(&one), "type": "library" },
            { "name": "two.msp.mzlib", "sha256": sha256_hex(&two), "type": "library" }],
        "steps": [{ "id": "m", "step": "spectra.match@1",
            "in": { "query": "file:q.mgf", "library": ["file:one.mzlib", "file:two.msp.mzlib"] },
            "params": { "min_shared": 1, "min_score": 0.3 } }] })
    .to_string();
    let files = json!({ "q.mgf": mgf, "one.mzlib": "installed:f:one.mzlib", "two.msp.mzlib": "installed:f:two.msp" });
    let st = State::new();
    st.set_data_folder(tmp.path().join("app"));
    st.set_flow_folder(tmp.path().join("flow"));
    st.libs.set_root(libs);
    Bench {
        tmp,
        st,
        plan,
        files,
    }
}

impl Bench {
    fn ask(&self, op: &str) -> mzlab_core::Result<Value> {
        let body = json!({ "plan": self.plan, "files": self.files });
        let a = self.st.rpc(op, &body, &[])?;
        Ok(serde_json::from_str(&text(a)).unwrap())
    }

    fn refused(&self, key: &str, name: &str) {
        for op in ["flow/reuse", "flow/run", "flow/live/start"] {
            let e = self.ask(op).expect_err(op);
            assert_eq!(e.key, key, "{op}");
            assert!(format!("{e:?}").contains(name), "{op}: {e:?}");
        }
    }
}

#[test]
fn the_app_gives_the_candidates_of_flow_run_and_lists_the_libraries() {
    let b = bench();
    // the same files by name, as a user gives them to `mzlab-cli flow run`
    let (dir, work) = (b.tmp.path().join("cli"), b.tmp.path().join("cli_out"));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::create_dir_all(&work).unwrap();
    let libs = b.tmp.path().join("libs");
    std::fs::copy(libs.join("one.mzlib"), dir.join("one.mzlib")).unwrap();
    std::fs::copy(libs.join(".mzlab/two.msp.mzlib"), dir.join("two.msp.mzlib")).unwrap();
    std::fs::write(dir.join("q.mgf"), b.files["q.mgf"].as_str().unwrap()).unwrap();
    mzlab_cli::flow::run_plan(b.plan.as_bytes(), &dir, &work, 1, None).unwrap();
    let want = std::fs::read_to_string(work.join("m.json")).unwrap();
    assert!(want.contains("alpha") && want.contains("beta"), "{want}");
    assert!(
        want.contains("two.msp.mzlib"),
        "a shared entry names both files: {want}"
    );

    let out = b.ask("flow/run").unwrap();
    let made = Path::new(out["dir"].as_str().unwrap()).join("m.json");
    assert_eq!(std::fs::read_to_string(made).unwrap(), want);
    let prov: Value = serde_json::from_str(out["prov"].as_str().unwrap()).unwrap();
    let plan: Value = serde_json::from_str(&b.plan).unwrap();
    let ent = prov["entity"].as_object().unwrap();
    for i in &plan["inputs"].as_array().unwrap()[1..] {
        assert!(
            ent.values()
                .any(|e| e["label"] == i["name"] && e["sha256"] == i["sha256"]),
            "{} in {prov}",
            i["name"]
        );
    }
    // the preview before Run finds the step already made
    assert_eq!(b.ask("flow/reuse").unwrap()["reused"], 1);
}

#[test]
fn a_changed_or_missing_library_is_refused_by_name() {
    let b = bench();
    let file = b.tmp.path().join("libs/one.mzlib");
    let other = library(&[entry("gamma", "CCCCCCCCCCCCCC", 310.2, &OTHER)]);
    std::fs::write(&file, other).unwrap();
    b.refused("err.flow.library.changed", "one.mzlib");
    std::fs::remove_file(&file).unwrap();
    b.refused("err.flow.library.missing", "one.mzlib");
}
