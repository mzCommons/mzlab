//! `prov/1` names the value every file of a `features.detect` step really used: two unit-resolution files of different mass defect are two entries in input
//! order (the first file used to stand for the series), and a profile file records the floor its detection read after the centroiding adjusted it.

use std::path::PathBuf;

use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};
use serde_json::Value;

use crate::flow_run_tests::{flow_run, p};

/// Q1 scans of a centroid unit-resolution file whose ions sit at an integer plus `defect` (and jitter of a few mDa).
fn mzml_defect(seed: u64, defect: f64) -> Vec<u8> {
    let mut w = MzmlWriter::new(
        Vec::new(),
        &Header {
            run: format!("d{seed}"),
            ..Default::default()
        },
    )
    .unwrap();
    let n = 200;
    w.open_spectra(n).unwrap();
    for i in 0..n {
        let rt = 0.5 + 0.05 * i as f64;
        let mut peaks: Vec<(f64, f32)> = Vec::new();
        for (k, c) in [4.0, 5.0, 6.0, 7.0].iter().enumerate() {
            let mz = 200.0 + 37.0 * k as f64 + defect + 0.004 * ((i + k) % 3) as f64;
            let v = 2.0e5 * (-0.5 * ((rt - c) / 0.1).powi(2)).exp() + 800.0;
            peaks.push((mz, v as f32));
        }
        for j in 0..30 {
            let mz = 110.0 + 9.0 * j as f64 + defect + 0.003 * ((i + j) % 4) as f64;
            peaks.push((mz, (900 + 40 * ((i * 7 + j) % 11)) as f32));
        }
        peaks.sort_by(|a, b| a.0.total_cmp(&b.0));
        w.spectrum(&Spectrum {
            index: i,
            id: format!("sample=1 period=1 cycle={} experiment=1", i + 1),
            level: 1,
            rt,
            polarity: 1,
            profile: false,
            filter: "+ p ESI Q1MS [100.000-400.000]".into(),
            precursor: None,
            mz: peaks.iter().map(|q| q.0).collect(),
            intensity: peaks.iter().map(|q| q.1).collect(),
            wide: None,
        })
        .unwrap();
    }
    w.close_spectra().unwrap();
    w.finish().unwrap()
}

const PLAN: &str = r#"{"format":"mzflow/2","inputs":[{"name":"d10.mzML","type":"raw"},{"name":"d40.mzML","type":"raw"}],"steps":[
{"id":"idx","step":"index.mzidx@1","in":{"source":["file:d10.mzML","file:d40.mzML"]}},
{"id":"det","step":"features.detect@3","in":{"index":["idx.index"]}}]}"#;

/// The folder of `flow run` over `files` (`name`, bytes) with `plan`, and the `det` activity of its `prov.json`.
fn run(tag: &str, plan: &str, files: &[(&str, Vec<u8>)]) -> (PathBuf, Value) {
    let dir = std::env::temp_dir().join(format!("mzlab_cli_provest_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("data")).unwrap();
    for (n, b) in files {
        std::fs::write(dir.join("data").join(n), b).unwrap();
    }
    std::fs::write(dir.join("plan.json"), plan).unwrap();
    let out = dir.join("out");
    let o = flow_run(&[
        p(&dir.join("plan.json")),
        "--in",
        p(&dir.join("data")),
        "--out",
        p(&out),
    ]);
    assert_eq!(o.code, 0, "{tag}: {}", o.stderr);
    let prov = std::fs::read_to_string(out.join("prov.json")).unwrap();
    let prov: Value = serde_json::from_str(&prov).unwrap();
    (out, prov["activity"]["det"].clone())
}

/// The number after `key:` in the recipe text a `.mzfeatf` carries.
fn used(file: &std::path::Path, key: &str) -> f64 {
    let bytes = std::fs::read(file).unwrap();
    let (_, meta) = mzlab_feat::store::read_file(&bytes).unwrap();
    let text = meta
        .get("recipe")
        .and_then(|r| r.str())
        .unwrap()
        .to_string();
    let at = text
        .find(&format!("{key}: "))
        .unwrap_or_else(|| panic!("{key} in {text}"));
    let tail = &text[at + key.len() + 2..];
    let end = tail
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
        .unwrap_or(tail.len());
    tail[..end].parse().unwrap()
}

#[test]
fn two_files_of_different_mass_defect_are_two_entries_in_prov() {
    let files = [
        ("d10.mzML", mzml_defect(1, 0.10)),
        ("d40.mzML", mzml_defect(2, 0.40)),
    ];
    let (out, det) = run("defect", PLAN, &files);
    let list = det["by_file"]["mass_defect"]
        .as_array()
        .unwrap_or_else(|| panic!("{det}"));
    let names: Vec<&str> = list.iter().map(|e| e["file"].as_str().unwrap()).collect();
    assert_eq!(names, ["d10.mzML", "d40.mzML"]);
    let (a, b) = (
        list[0]["value"].as_f64().unwrap(),
        list[1]["value"].as_f64().unwrap(),
    );
    assert!(
        (a - 0.10).abs() < 0.01 && (b - 0.40).abs() < 0.01,
        "{a} {b}"
    );
    assert!(list.iter().all(|e| e.get("proof").is_some()), "{det}");
    // each value was measured on the file it stands beside, not on the first file of the series
    for e in list {
        assert_eq!(e["proof"], "profile of the file it detects", "{det}");
    }
    // no step-level value that stands for the series
    assert!(det["params"].get("mass_defect").is_none(), "{det}");
    assert!(det["estimates"].get("mass_defect").is_none(), "{det}");
    // the values are the ones each file's detection used
    for (e, f) in list.iter().zip(["d10", "d40"]) {
        let file = std::fs::read_dir(&out)
            .unwrap()
            .map(|x| x.unwrap().path())
            .find(|x| {
                x.to_string_lossy().contains(f) && x.extension().is_some_and(|e| e == "mzfeatf")
            })
            .unwrap();
        assert!((used(&file, "defect") - e["value"].as_f64().unwrap()).abs() < 1e-3);
    }
}

#[test]
fn files_that_agree_keep_the_step_level_value() {
    let files = [
        ("d10.mzML", mzml_defect(1, 0.10)),
        ("d40.mzML", mzml_defect(3, 0.10)),
    ];
    let (_, det) = run("agree", PLAN, &files);
    assert!(det.get("by_file").is_none(), "{det}");
    assert!(
        (det["params"]["mass_defect"].as_f64().unwrap() - 0.10).abs() < 0.01,
        "{det}"
    );
}

/// A profile unit-resolution file is centroided before it is detected, and its floor comes from the centroids (`lrscreen::adjusted`): `prov/1` names the floor
/// the detection used, not the one read from the profile before the adjustment.
#[test]
fn a_profile_file_records_the_floor_its_detection_used() {
    let plan = r#"{"format":"mzflow/2","inputs":[{"name":"p0.mzML","type":"raw"}],"steps":[
{"id":"idx","step":"index.mzidx@1","in":{"source":["file:p0.mzML"]}},
{"id":"det","step":"features.detect@3","in":{"index":["idx.index"]}}]}"#;
    let files = [(
        "p0.mzML",
        crate::flow_nominal_tests::recipe::profile_mzml(10, 1500.0, 1.0),
    )];
    let (out, det) = run("floor", plan, &files);
    let file = std::fs::read_dir(&out)
        .unwrap()
        .map(|x| x.unwrap().path())
        .find(|x| x.extension().is_some_and(|e| e == "mzfeatf"))
        .unwrap();
    let floor = det["params"]["floor"]
        .as_f64()
        .unwrap_or_else(|| panic!("{det}"));
    assert_eq!(floor, used(&file, "floor"), "{det}");
    assert!(det["estimates"].get("floor").is_some(), "{det}");
}

/// The record the page writes (the reports of the jobs with the estimates `job_meta` gives for each file, through `record_prov`) is the `prov.json` of `flow run`
/// for the two files: the same entries per file, the same bytes (the wasm leg of this is `tests/test_flow_prov_estimates_wasm.py`, which runs the same route in
/// the `.wasm` modules).
#[test]
fn the_page_writes_the_prov_of_flow_run_for_files_of_different_defect() {
    use crate::flow_base::flow_record_tests::{meta_for, report, same_record};
    let files = [
        ("d10.mzML", mzml_defect(1, 0.10)),
        ("d40.mzML", mzml_defect(2, 0.40)),
    ];
    let (out, _) = run("page", PLAN, &files);
    let plan = std::fs::read_to_string(out.join("plan.json")).unwrap();
    let mut jobs = Vec::new();
    for f in ["d10", "d40"] {
        let (item, idx, det) = (
            format!("{f}.mzML"),
            format!("idx-{f}.mzidx"),
            format!("det-{f}.mzfeatf"),
        );
        jobs.push(report(
            &out,
            ("idx", Some(&item)),
            ("index", &idx, "mzidx"),
            None,
        ));
        let meta = meta_for(&out, &plan, ("det", "idx-d10.mzidx", &idx), None);
        jobs.push(report(
            &out,
            ("det", Some(&item)),
            ("peaks", &det, "peaks"),
            Some(meta),
        ));
    }
    let prov = same_record(&out, &plan, &jobs);
    assert!(
        prov.contains("\"by_file\":{\"mass_defect\":[{\"file\":\"d10.mzML\""),
        "{prov}"
    );
}

/// Every proof of a detection names the file it detects (a floor or a minimum height measured on the noise lump of that file too); an alignment and a gap
/// filling run on the recipe of the series, so theirs keep naming the first file of the series.
#[test]
fn detection_proofs_name_their_file_and_the_series_steps_the_first_file() {
    let plan = r#"{"format":"mzflow/2","inputs":[{"name":"d10.mzML","type":"raw"},{"name":"d40.mzML","type":"raw"}],"steps":[
{"id":"idx","step":"index.mzidx@1","in":{"source":["file:d10.mzML","file:d40.mzML"]}},
{"id":"det","step":"features.detect@3","in":{"index":["idx.index"]}},
{"id":"ali","step":"features.align@1","in":{"peaks":["det.peaks"]}},
{"id":"gap","step":"features.gapfill@1","in":{"table":"ali.table","index":["idx.index"]}}]}"#;
    let files = [
        ("d10.mzML", mzml_defect(1, 0.10)),
        ("d40.mzML", mzml_defect(2, 0.40)),
    ];
    let (out, det) = run("series", plan, &files);
    let prov: Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("prov.json")).unwrap()).unwrap();
    let texts = |v: &Value| -> Vec<String> {
        let mut found = Vec::new();
        let mut stack = vec![v.clone()];
        while let Some(x) = stack.pop() {
            match x {
                Value::String(s) if s.contains(" of the ") => found.push(s),
                Value::Array(a) => stack.extend(a),
                Value::Object(o) => stack.extend(o.into_iter().map(|kv| kv.1)),
                _ => {}
            }
        }
        found
    };
    let proofs = |a: &Value| {
        let mut t = texts(&a["estimates"]);
        t.extend(texts(&a["by_file"]));
        t
    };
    let own = proofs(&det);
    assert!(!own.is_empty(), "{det}");
    assert!(
        own.iter().all(|t| t.ends_with("of the file it detects")),
        "{own:?}"
    );
    for id in ["ali", "gap"] {
        let a = &prov["activity"][id];
        let series = proofs(a);
        assert!(!series.is_empty(), "{id}: {a}");
        assert!(
            series.iter().all(|t| !t.contains("the file it detects")),
            "{id}: {series:?}"
        );
        assert!(
            series
                .iter()
                .any(|t| t.ends_with("of the first file of the series")),
            "{id}: {series:?}"
        );
    }
}
