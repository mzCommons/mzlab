//! The correction of RT says what it did, end to end: twelve files (four of them blanks that show only a few ions) with a drift of 0.04 min per file.
//! With ions every real file shares, the anchors are found, the blanks are left out of the count and the record names the anchors of every file; with
//! only two shared ions the correction is off, and the record, the step's warnings and stderr say so (`warn.feat.rtwarp.noAnchors`). The page reads the
//! same note from the stored peaks (`job_meta`), so the note of the record is the one `series_note` gives on them. Invented values.

use super::{meta_for, Held};
use crate::flow_run_tests::{flow_run, p};
use mzlab_core::json::Value;
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};

const FILES: usize = 12;

/// One file of the series: Gaussian peaks of height 3e5 at `ions` = (m/z, RT of the apex), every apex moved by the drift of file `k`.
fn mzml(k: usize, ions: &[(f64, f64)]) -> Vec<u8> {
    let head = Header {
        run: format!("f{k:02}"),
        ..Default::default()
    };
    let mut w = MzmlWriter::new(Vec::new(), &head).unwrap();
    let n = 500;
    w.open_spectra(n).unwrap();
    let drift = 0.04 * k as f64 + 0.005 * (k as f64 / 2.5).sin();
    for i in 0..n {
        let rt = 0.02 * i as f64;
        let mut peaks: Vec<(f64, f32)> = vec![(150.0, 50.0)];
        for &(mz, c) in ions {
            let g = (-0.5 * ((rt - c - drift) / 0.05).powi(2)).exp();
            peaks.push((mz, (3e5 * g).max(50.0) as f32));
        }
        w.spectrum(&Spectrum {
            index: i,
            id: format!("scan={}", i + 1),
            level: 1,
            rt,
            polarity: 1,
            filter: "TOFMS + c ESI Full ms [100.0000-1000.0000]".into(),
            mz: peaks.iter().map(|q| q.0).collect(),
            intensity: peaks.iter().map(|q| q.1).collect(),
            ..Default::default()
        })
        .unwrap();
    }
    w.close_spectra().unwrap();
    w.finish().unwrap()
}

/// The ions of file `k`: `shared` ions of the batch (a blank, every third file, shows only its first two) and, in `own`, ions no other file has.
fn ions(k: usize, shared: usize, own: usize) -> Vec<(f64, f64)> {
    let batch = (0..shared).map(|i| (200.0 + 25.0 * i as f64, 1.0 + 0.6 * i as f64));
    let batch: Vec<_> = batch.take(if k % 3 == 2 { 2 } else { shared }).collect();
    let alone = (0..own).map(|j| (700.0 + 3.0 * (k * own + j) as f64, 1.2 + 0.7 * j as f64));
    batch.into_iter().chain(alone).collect()
}

fn plan() -> String {
    let names: Vec<String> = (0..FILES).map(|k| format!("f{k:02}.mzML")).collect();
    let inputs: Vec<String> = names
        .iter()
        .map(|n| format!("{{\"name\":\"{n}\",\"type\":\"raw\"}}"))
        .collect();
    let src: Vec<String> = names.iter().map(|n| format!("\"file:{n}\"")).collect();
    format!(
        "{{\"format\":\"mzflow/2\",\"inputs\":[{}],\"steps\":[\
         {{\"id\":\"idx\",\"step\":\"index.mzidx@1\",\"in\":{{\"source\":[{}]}}}},\
         {{\"id\":\"det\",\"step\":\"features.detect@1\",\"in\":{{\"index\":[\"idx.index\"]}},\"params\":{{\"min_points\":3,\"min_height\":5000}}}},\
         {{\"id\":\"ali\",\"step\":\"features.align@1\",\"in\":{{\"peaks\":[\"det.peaks\"]}},\"params\":{{\"rt_warp\":\"loess\"}}}}]}}",
        inputs.join(","),
        src.join(",")
    )
}

/// `flow run` over twelve files made by `ions`: (stderr, prov, run folder).
fn run(tag: &str, shared: usize, own: usize) -> (String, Value, std::path::PathBuf) {
    run_plan(tag, shared, own, plan())
}

fn run_plan(
    tag: &str,
    shared: usize,
    own: usize,
    text: String,
) -> (String, Value, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("mzlab_cli_warp_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("data")).unwrap();
    for k in 0..FILES {
        std::fs::write(
            dir.join("data").join(format!("f{k:02}.mzML")),
            mzml(k, &ions(k, shared, own)),
        )
        .unwrap();
    }
    std::fs::write(dir.join("plan.json"), text).unwrap();
    let out = dir.join("out");
    let o = flow_run(&[
        p(&dir.join("plan.json")),
        "--in",
        p(&dir.join("data")),
        "--out",
        p(&out),
    ]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let prov = mzlab_core::json::parse(&std::fs::read(out.join("prov.json")).unwrap()).unwrap();
    (o.stderr, prov, out)
}

/// The `file` note of the alignment in the record.
fn file_of(prov: &Value) -> Option<Value> {
    let ali = prov.get("activity").and_then(|a| a.get("ali"))?;
    ali.get("files").and_then(|f| f.get("")).cloned()
}

/// The `rt_warp` note and the warnings the record gives the alignment.
fn said(prov: &Value) -> (Value, Vec<String>) {
    let ali = prov.get("activity").and_then(|a| a.get("ali")).unwrap();
    let note = ali
        .get("files")
        .and_then(|f| f.get(""))
        .and_then(|n| n.get("rt_warp"))
        .cloned();
    let warnings = ali.get("warnings").map_or(vec![], |w| {
        w.arr()
            .iter()
            .filter_map(Value::str)
            .map(str::to_string)
            .collect()
    });
    (note.expect("the rt_warp note of the alignment"), warnings)
}

/// What the page reads: the meta `job_meta` gives for the alignment on the stored peaks of the run, its `file` note and its warnings.
fn page_note(out: &std::path::Path) -> (Option<Value>, Vec<String>) {
    let meta = page_file(out);
    let note = meta.get("file").and_then(|f| f.get("rt_warp")).cloned();
    let warnings = meta.get("warnings").map_or(vec![], |w| {
        w.arr()
            .iter()
            .filter_map(Value::str)
            .map(str::to_string)
            .collect()
    });
    (note, warnings)
}

fn page_file(out: &std::path::Path) -> Value {
    let peaks = (0..FILES)
        .map(|k| std::fs::read(out.join(format!("det-f{k:02}.mzfeatf"))).unwrap())
        .collect();
    let plan = std::fs::read_to_string(out.join("plan.json")).unwrap();
    let mut held = Held(peaks);
    let text = meta_for(
        out,
        &plan,
        ("ali", "idx-f00.mzidx", "idx-f00.mzidx"),
        Some(&mut held),
    );
    mzlab_core::json::parse(text.as_bytes()).unwrap()
}

#[test]
fn the_anchors_are_found_over_the_real_files_and_the_record_names_them() {
    let (_, prov, out) = run("found", 12, 0);
    let (note, warnings) = said(&prov);
    let n = |k: &str| note.get(k).and_then(Value::f64).unwrap();
    assert_eq!(note.get("state").and_then(Value::str), Some("applied"));
    assert_eq!(n("files"), 12.0);
    assert_eq!(n("active_files"), 8.0, "the four blanks do not count");
    assert!(n("anchors") >= 3.0);
    let per: Vec<f64> = note
        .get("per_file")
        .unwrap()
        .arr()
        .iter()
        .filter_map(Value::f64)
        .collect();
    assert!(per.len() == 12 && per[2] < per[0], "{per:?}");
    assert!(warnings.is_empty(), "{warnings:?}");
    // the line the step prints as it ends (`progress_line`): printed as the job ends, so it is read here from the same note
    let line = crate::flow_run::rt_warp_line(file_of(&prov).as_ref());
    assert!(
        line.starts_with("\n  RT correction (loess): 12 anchors; per file: 12, 12, 2,"),
        "{line}"
    );
    let (page, page_warnings) = page_note(&out);
    assert_eq!(page.as_ref(), Some(&note));
    assert_eq!(page_warnings, warnings);
}

#[test]
fn two_shared_ions_are_too_few_and_the_correction_says_it_is_off() {
    let (_, prov, out) = run("off", 2, 8);
    let (note, warnings) = said(&prov);
    assert_eq!(note.get("state").and_then(Value::str), Some("off"));
    assert_eq!(warnings, ["warn.feat.rtwarp.noAnchors"]);
    let line = crate::flow_run::rt_warp_line(file_of(&prov).as_ref());
    assert!(
        line.contains(
            "RT correction (loess) is off: 2 anchors found (3 needed) over 12 of 12 files; per file: 2, 2, 2,"
        ),
        "{line}"
    );
    let (page, page_warnings) = page_note(&out);
    assert_eq!(page.as_ref(), Some(&note));
    assert_eq!(page_warnings, warnings);
}

#[test]
fn a_run_without_rt_warp_says_nothing_of_it() {
    assert_eq!(crate::flow_run::rt_warp_line(None), "");
}

#[test]
fn drift_is_measured_without_changing_the_alignment() {
    let plain = plan().replace(r#","params":{"rt_warp":"loess"}"#, "");
    assert!(!plain.contains("rt_warp"));
    let (_, prov, out) = run_plan("diagnose", 12, 0, plain.clone());
    let file = file_of(&prov).unwrap();
    assert!(file.get("rt_warp").is_none());
    let drift = file.get("rt_drift").unwrap();
    let span = drift.get("span_min").and_then(Value::f64).unwrap();
    // Files 0 through 10 carry the anchors. File 11 is a blank.
    assert!((span - 0.40).abs() < 0.02, "{span}");
    let line = crate::flow_run::rt_warp_line(Some(&file));
    assert!(line.contains("RT drift across files: 0.400 min"), "{line}");
    let page = page_file(&out);
    assert_eq!(
        page.get("file").and_then(|f| f.get("rt_drift")),
        Some(drift)
    );
    let (_, weak, _) = run_plan("weak", 2, 8, plain);
    assert!(file_of(&weak)
        .and_then(|f| f.get("rt_drift").cloned())
        .is_none());
}
