//! The spectrum commands on a level with profile and centroid scans (#6399): every command that reads such a scan answers, and a file with scans is
//! never said to have none. Synthetic data only.

use mzlab_core::json::{parse, Value};

use crate::extract::tests::{dir, run};

const STEP: f64 = 0.002;

/// High-resolution MS1 profile scans (single-precision index) and ion trap MS2 scans that change from profile to centroid half way.
fn mixed(tag: &str) -> (std::path::PathBuf, String) {
    use mzlab_core::mzmlwrite::{Header, MzmlWriter};
    let d = dir(tag);
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_spectra(8).unwrap();
    for k in 0..8 {
        let (level, profile) = (1 + (k % 2) as u8, k % 2 == 0 || k < 4);
        let pts: Vec<(f64, f32)> = if profile {
            (-25..=25)
                .map(|i| {
                    let y = 700.0 * (-0.5 * (f64::from(i) / 4.0).powi(2)).exp();
                    (210.1 + f64::from(i) * STEP, y as f32)
                })
                .collect()
        } else {
            vec![(210.1, 300.0)]
        };
        let (mz, intensity) = pts.into_iter().unzip();
        let s = mzlab_core::mzml::Spectrum {
            index: k,
            id: format!("scan={}", k + 1),
            level,
            rt: k as f64,
            polarity: 1,
            profile,
            filter: [
                "FTMS + p ESI Full ms [100.0000-500.0000]",
                "ITMS + c ESI d Full ms2 410.20@cid35.00 [110.00-420.00]",
            ][k % 2]
                .into(),
            precursor: (level == 2).then_some(410.2),
            mz,
            intensity,
            ..Default::default()
        };
        w.spectrum(&s).unwrap();
    }
    w.close_spectra().unwrap();
    let f = d.join("mixed.mzML");
    std::fs::write(&f, w.finish().unwrap()).unwrap();
    (d, f.to_string_lossy().into_owned())
}

#[test]
fn every_command_reads_the_scans_of_a_mixed_level() {
    let (d, f) = mixed("mixed_level");
    let mode = |scan: &str| {
        let o = run(&["spectrum", "get", &f, "--scan", scan]);
        assert_eq!(o.code, 0, "{}", o.stderr);
        let v = parse(&o.stdout).unwrap();
        let answer = v.get("evidence").and_then(|e| e.get("answer")).unwrap();
        answer.get("mode").and_then(Value::str).unwrap().to_string()
    };
    assert_eq!(
        (mode("2"), mode("6")),
        ("profile".into(), "centroid".into())
    );
    // a profile scan against a centroid scan: the same ion, the cosine is 1
    let o = run(&["spectrum", "compare", &f, "--a-scan", "2", "--b-scan", "6"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let v = parse(&o.stdout).unwrap();
    assert_eq!(v.get("cosine").and_then(Value::f64), Some(1.0));
    // a high-resolution profile level: `compare` reads its spacing from the file, as `get` does
    let one = ["spectrum", "compare", &f, "--ms-level", "1"];
    let o = run(&[&one[..], &["--a-rt", "0", "--b-rt", "2"]].concat());
    assert_eq!(o.code, 0, "{}", o.stderr);
    let o = run(&["spectrum", "export", &f, "--scan", "2", "--format", "mgf"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(String::from_utf8_lossy(&o.stdout).contains("210.1"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_file_with_scans_is_not_said_to_have_none() {
    let (d, f) = mixed("mixed_absent");
    for args in [
        vec!["spectrum", "get", &f, "--rt", "0,7", "--ms-level", "3"],
        vec![
            "spectrum",
            "export",
            &f,
            "--rt",
            "1",
            "--ms-level",
            "3",
            "--format",
            "mgf",
        ],
        vec![
            "spectrum",
            "get",
            &f,
            "--rt",
            "0,1",
            "--ms-level",
            "3",
            "--bin",
            "nominal",
        ],
    ] {
        let o = run(&args);
        assert!(
            !o.stderr.contains("err.scan.none"),
            "{args:?}: {}",
            o.stderr
        );
    }
    let _ = std::fs::remove_dir_all(d);
}

fn ms2_mzml(selected: &str, window: Option<f64>) -> String {
    use crate::flow_quant_targets_tests::common_quant::{mzml_of, sample};
    let ion = sample()[0];
    let xml = String::from_utf8(mzml_of(&[(vec![ion.0], vec![ion.2])])).unwrap();
    let isolation = window.map_or_else(String::new, |target| format!(
        r#"<isolationWindow><cvParam accession="MS:1000827" value="{target}"/><cvParam accession="MS:1000828" value="1"/><cvParam accession="MS:1000829" value="1"/></isolationWindow>"#
    ));
    xml.replace(r#"name="ms level" value="1""#, r#"name="ms level" value="2""#)
        .replace("</scanList>", &format!(
            r#"</scanList><precursorList count="1"><precursor>{isolation}<selectedIonList count="1"><selectedIon><cvParam accession="MS:1000744" value="{selected}"/></selectedIon></selectedIonList></precursor></precursorList>"#
        ))
}

fn ms2_mzxml(selected: &str) -> String {
    format!(
        r#"<mzXML><msRun scanCount="1"><scan num="1" msLevel="2" retentionTime="PT60S" peaksCount="2"><precursorMz>{selected}</precursorMz><peaks precision="32" byteOrder="network" pairOrder="m/z-int">QtwAAEEgAABC8AAAQaAAAA==</peaks></scan></msRun></mzXML>"#
    )
}

fn check_precursor(ext: &str, xml: String, expected: Option<f64>) {
    let d = dir("precursor_metadata");
    let file = d.join(format!("one.{ext}"));
    std::fs::write(&file, xml).unwrap();
    let file = file.to_str().unwrap();
    let cache = d.join("cache");
    let cache = cache.to_str().unwrap();
    for command in ["list", "header"] {
        let mut args = vec!["spectrum", command, file];
        if command == "header" {
            args.extend(["--scan", "1"]);
        }
        let fresh = run(&args);
        assert_eq!(fresh.code, 0, "{}", fresh.stderr);
        assert_eq!(
            fresh.stderr.contains("warn.scan.invalidIsolation"),
            expected.is_none(),
            "{ext} {command}"
        );
        let doc = parse(&fresh.stdout).unwrap();
        let prec = if command == "header" {
            assert_eq!(doc.get("iso").unwrap().is_null(), expected.is_none());
            doc.get("prec").unwrap()
        } else {
            doc.get("scans")
                .unwrap()
                .at(0)
                .unwrap()
                .get("precursor_mz")
                .unwrap()
        };
        assert_eq!(prec.is_null(), expected.is_none());
        assert_eq!(prec.f64(), expected);
        args.extend(["--cache", cache]);
        for pass in 0..2 {
            let cached = run(&args);
            assert_eq!(cached.code, 0, "{}", cached.stderr);
            assert_eq!(cached.stdout, fresh.stdout);
            assert_eq!(
                cached.stderr.contains("warn.scan.invalidIsolation"),
                expected.is_none()
            );
            let status = if command == "list" && pass == 0 {
                "index built"
            } else {
                "index reused"
            };
            assert!(cached.stderr.contains(status), "{}", cached.stderr);
        }
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn invalid_precursors_keep_the_scan_without_inventing_a_window() {
    for bad in ["NaN", "Inf", "1e999"] {
        check_precursor("mzXML", ms2_mzxml(bad), None);
        check_precursor("mzML", ms2_mzml(bad, None), None);
    }
    let ion = crate::flow_quant_targets_tests::common_quant::sample()[0].0;
    check_precursor("mzXML", ms2_mzxml(&ion.to_string()), Some(ion));
    check_precursor("mzML", ms2_mzml(&ion.to_string(), None), Some(ion));
    check_precursor("mzML", ms2_mzml("NaN", Some(ion)), Some(ion));
}
