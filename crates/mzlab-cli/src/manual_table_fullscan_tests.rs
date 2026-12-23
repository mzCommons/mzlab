//! `mzlab-cli peak table FILE --ions` on a full-scan file: the scan type and the factor come from its scans (as `trace xic --ions` reads them), one
//! factor for every channel of the sample, the bytes of `trace xic --ions` then `--traces`. Synthetic files of a known factor, one per scan type.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::path::{Path, PathBuf};

use mzlab_core::json::parse;
use mzlab_core::mzml::{ChromKind, Chromatogram, Spectrum};
use mzlab_core::mzmlwrite::{Header, MzmlWriter, SpectrumExtra};

use crate::execute;

/// Scans every 3 s of counts (whole numbers of 20 cps) with an ion at 241.3 peaking at 3 min, and the same peak as one SRM channel. `kind` is the
/// SCIEX experiment the scans name (`None`: no name, the scan type is `other`).
fn fullscan(kind: Option<&str>) -> Vec<u8> {
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    let n = 120;
    let peak = |rt: f64| (40.0 * (-0.5 * ((rt - 3.0) / 0.15).powi(2)).exp()).round() * 20.0;
    w.open_spectra(n).unwrap();
    for i in 0..n {
        let rt = 0.5 + 0.05 * i as f64;
        let mut peaks = vec![(150.0 + (i % 7) as f64, 20.0f32)];
        if peak(rt) > 0.0 {
            peaks.push((241.3, peak(rt) as f32));
        }
        peaks.sort_by(|a, b| a.0.total_cmp(&b.0));
        let sp = Spectrum {
            index: i,
            id: format!("sample=1 period=1 cycle={} experiment=1", i + 1),
            level: 1,
            rt,
            polarity: 1,
            profile: false,
            filter: "+ p ESI Q1MS [100.000-400.000]".into(),
            precursor: None,
            mz: peaks.iter().map(|p| p.0).collect(),
            intensity: peaks.iter().map(|p| p.1).collect(),
            wide: None,
        };
        let extra = SpectrumExtra {
            params: kind
                .map(|k| ("analyst scan type".to_string(), k.to_string()))
                .into_iter()
                .collect(),
            ..Default::default()
        };
        w.spectrum_with(&sp, &extra).unwrap();
    }
    w.close_spectra().unwrap();
    w.open_chromatograms(1).unwrap();
    let time: Vec<f64> = (0..n).map(|i| 0.5 + 0.05 * i as f64).collect();
    let intensity = time.iter().map(|&t| peak(t) + 20.0).collect();
    w.chromatogram(&Chromatogram {
        index: 0,
        id: "SRM SIC Q1=241.3 Q3=100.1".into(),
        kind: ChromKind::Srm,
        q1: Some(241.3),
        q3: Some(100.1),
        unit: String::new(),
        time,
        intensity,
    })
    .unwrap();
    w.close_chromatograms().unwrap();
    w.finish().unwrap()
}

fn setup(tag: &str, kind: Option<&str>) -> (PathBuf, PathBuf, PathBuf) {
    let d = std::env::temp_dir().join(format!("mzlab_cli_fullscan_{tag}_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let (f, w) = (d.join("a.mzML"), d.join("w.json"));
    std::fs::write(&f, fullscan(kind)).unwrap();
    std::fs::write(&w, "[{\"file\":0,\"tr\":0,\"a\":2.5,\"b\":3.5}]").unwrap();
    (d, f, w)
}

fn table(f: &Path, w: &Path, extra: &[&str]) -> crate::Outcome {
    let mut a: Vec<String> = ["peak", "table"].map(String::from).into();
    a.push(f.display().to_string());
    a.extend(["--windows".into(), w.display().to_string(), "--ions".into()]);
    a.extend(extra.iter().map(|s| s.to_string()));
    execute(&a)
}

fn cell(o: &crate::Outcome, name: &str) -> String {
    assert_eq!(o.code, 0, "{}", o.stderr);
    let t = String::from_utf8(o.stdout.clone()).unwrap();
    let mut l = t.lines();
    let h: Vec<&str> = l.next().unwrap().split(',').collect();
    let r: Vec<&str> = l.next().unwrap().split(',').collect();
    r[h.iter().position(|c| *c == name).unwrap()].to_string()
}

/// The factor `trace xic --ions` gives the same file and flags: (`ions_per_cps`, scan type).
fn trace_factor(f: &Path, extra: &[&str]) -> (f64, String) {
    let mut a: Vec<String> = ["trace", "xic"].map(String::from).into();
    a.push(f.display().to_string());
    a.extend(["--mz", "241.3", "--da", "0.4", "--ions"].map(String::from));
    a.extend(extra.iter().map(|s| s.to_string()));
    let o = execute(&a);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let v = parse(&o.stdout).unwrap();
    let s = v.get("evidence").unwrap().get("ion_scale").unwrap();
    (
        s.get("ions_per_cps").unwrap().f64().unwrap(),
        s.get("scan_type").unwrap().str().unwrap().to_string(),
    )
}

/// (experiment named by the scans, scan type, flags, factor in ions per cps).
const CASES: [(Option<&str>, &str, &[&str], f64); 4] = [
    (Some("EMS"), "ems", &["--set", "fill_ms=100"], 0.05),
    (Some("EPI"), "epi", &["--set", "fill_ms=250"], 0.05),
    (
        Some("Q1"),
        "q1",
        &["--set", "scan_s=2,step_da=0.1,mass_lo=100,mass_hi=300"],
        0.001,
    ),
    // no method time: the data estimate, 1 / ion quantum of 20 cps
    (None, "other", &[], 0.05),
];

#[test]
fn a_full_scan_file_gives_the_factor_trace_xic_gives_for_each_scan_type() {
    for (k, (named, kind, flags, factor)) in CASES.iter().enumerate() {
        let (d, f, w) = setup(&format!("kinds{k}"), *named);
        let o = table(&f, &w, flags);
        let (want, scan) = trace_factor(&f, flags);
        assert_eq!(scan, *kind);
        assert_eq!(cell(&o, "ion_scan_type"), *kind);
        assert_eq!(cell(&o, "ion_source"), "trace", "{kind}");
        assert_eq!(cell(&o, "ions_per_cps").parse::<f64>().unwrap(), want);
        assert_eq!(want, *factor, "{kind}");
        assert!(
            !cell(&o, "area_ions").is_empty() && !cell(&o, "sn_ions").is_empty(),
            "{kind}"
        );
        assert!(
            o.stderr.contains(&format!(
                "ion scale: a: {kind} scans (the scans of the file"
            )),
            "{}",
            o.stderr
        );
        let _ = std::fs::remove_dir_all(d);
    }
}

#[test]
fn the_table_is_the_engine_text_for_the_traces_a_trace_xic_call_gives() {
    let (d, f, w) = setup("bytes", Some("EMS"));
    let flags = ["--set", "fill_ms=100"];
    let o = table(&f, &w, &flags);
    let (sec, _) = trace_factor(&f, &flags);
    let mut warn = String::new();
    let files = super::files_json(std::slice::from_ref(&f), &mut warn).unwrap();
    let doc = format!(
        "{{\"samples\":[{{\"scan_type\":\"ems\",\"scan_from\":\"the scans of the file (as trace xic --ions)\",\"fill_ms\":100,\"traces\":[{{\"ions_per_cps\":{sec}}}]}}]}}"
    );
    let want = mzlab_core::manint::table_text_ions(
        &files,
        "[{\"file\":0,\"tr\":0,\"a\":2.5,\"b\":3.5}]",
        false,
        &doc,
    )
    .unwrap();
    assert_eq!(String::from_utf8(o.stdout).unwrap(), want);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_named_scan_type_decides_over_the_one_the_scans_name() {
    let (d, f, w) = setup("named", Some("EMS"));
    let o = table(&f, &w, &["--scan-type", "epi", "--set", "fill_ms=250"]);
    assert_eq!(cell(&o, "ion_scan_type"), "epi");
    assert_eq!(cell(&o, "ions_per_cps"), "0.05");
    assert!(o.stderr.contains("scan type given"), "{}", o.stderr);
    let _ = std::fs::remove_dir_all(d);
}
