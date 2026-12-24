//! Tests of `file info`: its `items` and `channels` members are the documents of `file items` and `file channels`, on the synthetic files and on a `.wiff`.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::super::extract::tests::{mzml_file, run, synthetic};

fn text(o: &crate::Outcome) -> String {
    String::from_utf8(o.stdout.clone()).unwrap()
}

/// The channel ids of a document, in order.
fn ids(doc: &str) -> Vec<String> {
    let mut v = Vec::new();
    let mut rest = doc;
    while let Some(i) = rest.find("\"id\":\"") {
        rest = &rest[i + 6..];
        v.push(rest[..rest.find('"').unwrap()].to_string());
    }
    v
}

#[test]
fn info_holds_the_documents_of_items_and_channels() {
    let (dir, f) = mzml_file("info");
    let o = run(&["file", "info", &f]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let doc = text(&o);
    assert!(
        doc.starts_with("{\"schema\":\"file_info/1\",\"files\":["),
        "{doc}"
    );
    assert!(
        doc.ends_with("\n")
            && doc.contains("\"container\":\"mzml\"")
            && doc.contains("\"kind\":{\"proposed\":")
    );
    let items = text(&run(&["file", "items", &f]));
    let chans = text(&run(&["file", "channels", &f]));
    assert!(
        doc.contains(&format!("\"items\":{}", items.trim_end())),
        "items"
    );
    assert!(
        doc.contains(&format!("\"channels\":{}", chans.trim_end())),
        "channels"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn info_lists_the_channels_of_the_synthetic_files() {
    let Some(d) = synthetic() else { return };
    let mut files: Vec<PathBuf> = vec![
        d.join("B_MRM.mzML"),
        d.join("B_MS2.mzML"),
        d.join("C_IDA.mzML"),
        d.join("C_MRM-EPI.mzML"),
    ];
    if let Ok(rd) = std::fs::read_dir(d.join("canali")) {
        files.extend(
            rd.flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|e| e == "mzML")),
        );
    }
    for f in files {
        let f = f.to_string_lossy().into_owned();
        let info = run(&["file", "info", &f]);
        let chans = run(&["file", "channels", &f]);
        assert_eq!((info.code, chans.code), (0, 0), "{f}: {}", info.stderr);
        assert!(ids(&text(&info)).len() >= ids(&text(&chans)).len());
        assert!(text(&info).contains(text(&chans).trim_end()), "{f}");
    }
    // several files give one entry each, in order
    let (a, b) = (d.join("B_MRM.mzML"), d.join("B_MS2.mzML"));
    let two = text(&run(&[
        "file",
        "info",
        &a.to_string_lossy(),
        &b.to_string_lossy(),
    ]));
    assert_eq!(two.matches("\"container\":\"mzml\"").count(), 2);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn info_errors_have_their_codes() {
    let (dir, f) = mzml_file("info_err");
    assert_eq!(run(&["file", "info"]).code, 2);
    assert_eq!(run(&["file", "info", &f, "--sample", "1"]).code, 2);
    assert_eq!(run(&["file", "info", &f, "--bogus"]).code, 2);
    assert_eq!(run(&["file", "info", &format!("{f}.missing")]).code, 4);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn info_names_every_sample_of_a_wiff_and_reads_the_chosen_one() {
    let dir = std::env::temp_dir().join(format!("mzlab_cli_info_wiff_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let tools = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools");
    let made = Command::new("python3")
        .arg(tools.join("wiff_riferimento.py"))
        .arg(dir.join("in"))
        .output();
    if !made.is_ok_and(|o| o.status.success()) {
        assert!(
            std::env::var("MZLAB_GOLDEN_STRICT").is_err(),
            "python3 not available"
        );
        eprintln!("skipped: python3 not available");
        return;
    }
    let wiff = dir.join("in/two.wiff").to_string_lossy().into_owned();
    let first = run(&["file", "info", &wiff]);
    assert_eq!(first.code, 0, "{}", first.stderr);
    let d = text(&first);
    assert_eq!(d.matches("\"name\":\"two_s").count(), 2, "{d}");
    assert_eq!(
        d.matches("\"channels\":{").count(),
        1,
        "only the first sample is read: {d}"
    );
    let two = run(&["file", "info", &wiff, "--sample", "2"]);
    // sample 2 has no method: its transitions have no masses, so the answer is a partial one
    assert_eq!(two.code, 3, "{}", two.stderr);
    let (d2, want) = (
        text(&two),
        text(&run(&["file", "channels", &wiff, "--sample", "2"])),
    );
    assert!(
        d2.contains(want.trim_end()) && d2.contains("\"proposed\":\"lc-mrm\""),
        "{d2}"
    );
    let bad = run(&["file", "info", &wiff, "--sample", "9"]);
    assert_eq!(bad.code, 5, "{}", bad.stderr);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The Q1 mzML of `mzml_file` written again with MS-Numpress arrays.
fn numpress_twin(plain: &str) -> String {
    use mzlab_core::mzmlwrite::{Header, MzmlWriter, Options};
    let mut run = mzlab_core::mzml::read(&std::fs::read(plain).unwrap()[..]).unwrap();
    // The writer only uses Numpress for arrays of at least three points.
    let mut reference = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    reference.open_spectra(run.spectra.len()).unwrap();
    for s in &mut run.spectra {
        s.mz.extend([300.0, 301.0]);
        s.intensity.extend([10.0, 20.0]);
        reference.spectrum(s).unwrap();
    }
    reference.close_spectra().unwrap();
    std::fs::write(plain, reference.finish().unwrap()).unwrap();
    let mut w = MzmlWriter::with_options(
        Vec::new(),
        &Header::default(),
        Options {
            numpress: true,
            ..Default::default()
        },
    )
    .unwrap();
    w.open_spectra(run.spectra.len()).unwrap();
    for s in &run.spectra {
        w.spectrum(s).unwrap();
    }
    w.close_spectra().unwrap();
    let f = Path::new(plain).with_file_name("np.mzML");
    let bytes = w.finish().unwrap();
    let xml = String::from_utf8_lossy(&bytes);
    assert!(xml.contains("MS:1002312") || xml.contains("MS:1002746"));
    std::fs::write(&f, bytes).unwrap();
    f.to_string_lossy().into_owned()
}

#[test]
fn a_numpress_mzml_is_read_through_its_reader_and_shown_as_an_mzml() {
    let (_dir, f) = mzml_file("info_np");
    let np = numpress_twin(&f);
    let (a, b) = (run(&["file", "info", &f]), run(&["file", "info", &np]));
    assert_eq!((a.code, b.code), (0, 0), "{}", b.stderr);
    let doc = text(&b);
    assert!(
        doc.contains("\"container\":\"mzml\"") && doc.contains("\"samples\":[{\"id\":null,"),
        "{doc}"
    );
    let channels = |p: &str| ids(&text(&run(&["file", "channels", p])));
    assert_eq!(channels(&f), channels(&np));
    let count = |d: &str, k: &str| {
        d[d.find(k).unwrap()..]
            .split([',', '}'])
            .next()
            .unwrap()
            .to_string()
    };
    for k in ["\"scans\":", "\"ms1\":", "\"ms2\":"] {
        assert_eq!(count(&text(&a), k), count(&doc, k), "{k}");
    }
}

/// `spectrum get` names a scan of a Numpress mzML: the peaks come from its reader, as the shell holds none (issue 4972).
#[test]
fn spectrum_get_reads_a_scan_of_a_numpress_mzml() {
    let (_dir, f) = mzml_file("get_np");
    let np = numpress_twin(&f);
    let (a, b) = (
        run(&["spectrum", "get", &f, "--scan", "1"]),
        run(&["spectrum", "get", &np, "--scan", "1"]),
    );
    assert_eq!((a.code, b.code), (0, 0), "{}", b.stderr);
    let n = |d: &str| {
        d.split("\"n_points\":")
            .nth(1)
            .and_then(|r| r.split(',').next())
            .map(str::to_string)
    };
    assert!(n(&text(&b)).is_some_and(|k| k != "0"), "{}", text(&b));
    assert_eq!(n(&text(&a)), n(&text(&b)));
}

#[test]
fn scanless_numpress_srm_preserves_header_polarity() {
    use mzlab_core::mzml::{ChromKind, Chromatogram};
    use mzlab_core::mzmlwrite::{Header, MzmlWriter, Options};
    let d = tempfile::tempdir().unwrap();
    for numpress in [false, true] {
        let mut w = MzmlWriter::with_options(
            Vec::new(),
            &Header::default(),
            Options {
                numpress,
                ..Default::default()
            },
        )
        .unwrap();
        w.open_chromatograms(1).unwrap();
        w.chromatogram(&Chromatogram {
            index: 0,
            id: "SRM SIC Q1=100 Q3=50 polarity=negative".into(),
            kind: ChromKind::Srm,
            q1: Some(100.0),
            q3: Some(50.0),
            unit: String::new(),
            time: vec![0.1, 0.2, 0.3],
            intensity: vec![2.0, 3.0, 1.0],
        })
        .unwrap();
        w.close_chromatograms().unwrap();
        let file = d.path().join(format!("srm-{numpress}.mzML"));
        let xml = String::from_utf8(w.finish().unwrap())
            .unwrap()
            .replace(" polarity=negative", "");
        std::fs::write(&file, xml).unwrap();
        let o = run(&["file", "info", &file.display().to_string()]);
        assert_eq!(o.code, 0, "{}", o.stderr);
        assert!(
            text(&o).contains(r#""polarity":"negative""#),
            "{}",
            text(&o)
        );
    }
}

#[test]
fn numpress_ms_keeps_plain_optical_spectra_for_uv_traces() {
    let (dir, f) = mzml_file("np_optical");
    let np = numpress_twin(&f);
    let mut spectra = String::new();
    for i in 120..122 {
        // Plain f64 wavelengths [250, 254, 258] and absorbances [1, 8, 2].
        spectra += &format!(
            r#"<spectrum index="{i}" id="uv={i}" defaultArrayLength="3">
<cvParam accession="MS:1000804" name="electromagnetic radiation spectrum"/>
<cvParam accession="MS:1000016" name="scan start time" value="{i}" unitName="second"/>
<binaryDataArrayList count="2">
<binaryDataArray encodedLength="32"><cvParam accession="MS:1000523"/><cvParam accession="MS:1000617"/><binary>AAAAAABAb0AAAAAAAMBvQAAAAAAAIHBA</binary></binaryDataArray>
<binaryDataArray encodedLength="32"><cvParam accession="MS:1000523"/><cvParam accession="MS:1000515"/><binary>AAAAAAAA8D8AAAAAAAAgQAAAAAAAAABA</binary></binaryDataArray>
</binaryDataArrayList></spectrum>"#
        );
    }
    let trace = |file: &str| {
        let xml = std::fs::read_to_string(file)
            .unwrap()
            .replace(
                r#"<spectrumList count="120""#,
                r#"<spectrumList count="122""#,
            )
            .replace("</spectrumList>", &(spectra.clone() + "</spectrumList>"));
        std::fs::write(file, xml).unwrap();
        let o = run(&["trace", "chrom", file, "--id", "uv:254", "--format", "csv"]);
        assert_eq!(o.code, 0, "{}", o.stderr);
        o.stdout
    };
    assert_eq!(trace(&f), trace(&np));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn numpress_mobility_array_survives_the_chromatogram_shell() {
    let (dir, f) = mzml_file("info_np_ims");
    let np = numpress_twin(&f);
    // The first scan has three points and no scalar mobility.
    let xml = std::fs::read_to_string(&np).unwrap()
        .replacen(r#"<binaryDataArrayList count="2">"#, r#"<binaryDataArrayList count="3">"#, 1)
        .replacen("</binaryDataArrayList>", r#"<binaryDataArray encodedLength="32"><cvParam accession="MS:1000523"/><cvParam accession="MS:1000576"/><cvParam accession="MS:1003008"/><binary>AAAAAAAA8D8AAAAAAADwPwAAAAAAAPA/</binary></binaryDataArray></binaryDataArrayList>"#, 1);
    std::fs::write(&np, xml).unwrap();
    let o = run(&["file", "info", &np]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let doc = text(&o);
    assert!(
        doc.contains(r#""IMS""#) && doc.contains(r#""ims":{"unit":"k0"}"#),
        "{doc}"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn batch_one_bad_file_keeps_good_files_and_single_keeps_exit_4() {
    let (dir, good1) = mzml_file("info_batch_a");
    let good2 = dir.join("c_good.mzML");
    let bad = dir.join("b_bad.mzML");
    std::fs::copy(&good1, &good2).unwrap();
    std::fs::write(&bad, b"NOT MZML").unwrap();
    let bad_s = bad.display().to_string();
    let g2_s = good2.display().to_string();

    let single = run(&["file", "info", &bad_s]);
    assert_eq!(single.code, 4, "{}", single.stderr);

    let batch = run(&["file", "info", &good1, &bad_s, &g2_s]);
    assert_eq!(batch.code, 1, "{}", batch.stderr);
    let doc = text(&batch);
    assert!(
        doc.contains("info_batch_a") && doc.contains("c_good.mzML"),
        "{doc}"
    );
    assert!(
        doc.contains("b_bad.mzML") && doc.contains("err.file.notMzml"),
        "{doc}"
    );
    assert!(
        batch.stderr.contains("1 of 3 failed (2 read)"),
        "{}",
        batch.stderr
    );
    let report_path = dir.join("report.json");
    let report_s = report_path.display().to_string();
    let batch_out = run(&["file", "info", &good1, &bad_s, &g2_s, "--out", &report_s]);
    assert_eq!(batch_out.code, 1, "{}", batch_out.stderr);
    let written = std::fs::read_to_string(&report_path).unwrap();
    assert!(
        written.contains("info_batch_a")
            && written.contains("c_good.mzML")
            && written.contains("b_bad.mzML"),
        "{written}"
    );
    let _ = std::fs::remove_dir_all(dir);
}
