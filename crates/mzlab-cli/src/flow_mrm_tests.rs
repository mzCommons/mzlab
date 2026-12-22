//! `features.mrm@1` through `flow run` on invented mzML files: the table is the bytes of `mzlab_feat::mrm::mrm_table`, the parameters reach it and the
//! record has its warnings.

use std::path::{Path, PathBuf};

use mzlab_core::json::Value;
use mzlab_core::mzml::{ChromKind, Chromatogram};
use mzlab_core::mzmlwrite::{Header, MzmlWriter, Options};
use mzlab_feat::flow_ms2::{Data, Source};
use mzlab_feat::mrm::mrm_table;

/// An mzML with one SRM chromatogram (0-8 min, a point every 0.6 s) for each ((Q1, Q3), RT, height) of `peaks`.
pub(crate) fn mrm_mzml(peaks: &[((f64, f64), f64, f64)]) -> Vec<u8> {
    let mut w =
        MzmlWriter::with_options(Vec::new(), &Header::default(), Options::default()).unwrap();
    w.open_chromatograms(peaks.len()).unwrap();
    for (index, &((q1, q3), rt, h)) in peaks.iter().enumerate() {
        let time: Vec<f64> = (0..800).map(|i| 0.01 * i as f64).collect();
        let y = |(i, t): (usize, &f64)| {
            20.0 + (i * 7 % 5) as f64 + h * (-0.5 * ((t - rt) / 0.05).powi(2)).exp()
        };
        let intensity = time.iter().enumerate().map(y).collect();
        w.chromatogram(&Chromatogram {
            index,
            id: format!("SRM SIC Q1={q1} Q3={q3} sample=1 transition={index}"),
            kind: ChromKind::Srm,
            q1: Some(q1),
            q3: Some(q3),
            unit: String::new(),
            time,
            intensity,
        })
        .unwrap();
    }
    w.close_chromatograms().unwrap();
    w.finish().unwrap()
}

fn fixture(tag: &str) -> (PathBuf, Vec<(&'static str, Vec<u8>)>) {
    let d = std::env::temp_dir().join(format!("mzlab_cli_mrm_{tag}_{}", std::process::id()));
    std::fs::create_dir_all(d.join("work")).unwrap();
    let (a, b) = ((300.1, 100.1), (310.2, 120.3));
    let files = vec![
        ("a.mzML", mrm_mzml(&[(a, 3.0, 9e3), (b, 5.0, 40.0)])),
        ("b.mzML", mrm_mzml(&[(a, 3.05, 5e3)])),
    ];
    for (n, bytes) in &files {
        std::fs::write(d.join(n), bytes).unwrap();
    }
    (d, files)
}

fn run(d: &Path, params: &str) -> (Vec<u8>, String) {
    let plan = format!(
        r#"{{"format":"mzflow/2","inputs":[{{"name":"a.mzML","type":"mzml"}},{{"name":"b.mzML","type":"mzml"}}],"steps":[
        {{"id":"m","step":"features.mrm@1","in":{{"source":["file:a.mzML","file:b.mzML"]}},"params":{params}}}]}}"#
    );
    let (r, prov) = crate::flow::run_plan(plan.as_bytes(), d, &d.join("work"), 1, None).unwrap();
    assert!(
        r.skipped.is_empty() && !prov.contains("\"error\""),
        "{prov}"
    );
    (std::fs::read(d.join("work/m.mzfeat")).unwrap(), prov)
}

#[test]
fn flow_run_writes_the_bytes_of_the_engine() {
    let (d, files) = fixture("bytes");
    let engine = |params: &[(String, Value)]| {
        let mut srcs: Vec<Source> = files.iter().map(|f| (f.0, Data::Bytes(&f.1))).collect();
        mrm_table(params, &mut srcs, 256 << 20).unwrap().table
    };
    assert_eq!(run(&d, "{}").0, engine(&[]));
    // a height under the small peak of the second transition gives it a row
    let low = [
        ("snr".to_string(), Value::Num(1.0)),
        ("min_height".to_string(), Value::Num(50.0)),
    ];
    let (got, _) = run(&d, r#"{"snr":1,"min_height":50}"#);
    assert_eq!(got, engine(&low));
    let rows = |b: &[u8]| mzlab_feat::store::read_table(b).unwrap().0.q3;
    assert_eq!(rows(&engine(&[])), [100.1]);
    assert!(rows(&got).contains(&120.3));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_record_has_the_warnings_of_the_step() {
    let (d, _) = fixture("warn");
    let bytes = std::fs::read(d.join("b.mzML")).unwrap();
    std::fs::write(d.join("b.mzML"), &bytes[..bytes.len() - 400]).unwrap();
    let (_, prov) = run(&d, "{}");
    assert!(prov.contains(mzlab_feat::mrm::WARN_CUT), "{prov}");
    let _ = std::fs::remove_dir_all(&d);
}
