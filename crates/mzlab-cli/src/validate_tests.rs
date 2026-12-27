//! `mzlab-cli file validate` in this process: exit codes, the lines, the JSON.
#![cfg(all(test, not(target_family = "wasm")))]

use std::path::PathBuf;

use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter, Options};

use crate::execute;

fn written(indexed: bool) -> Vec<u8> {
    let h = Header {
        run: "x".into(),
        ..Default::default()
    };
    let mut w = if indexed {
        MzmlWriter::indicizzato(Vec::new(), &h, Options::default())
    } else {
        MzmlWriter::new(Vec::new(), &h)
    }
    .unwrap();
    w.open_spectra(2).unwrap();
    for i in 0..2 {
        let sp = Spectrum {
            index: i,
            id: format!("scan={}", i + 1),
            level: 1,
            rt: i as f64,
            polarity: 1,
            mz: vec![100.5, 200.25],
            intensity: vec![5.0, 6.0],
            ..Default::default()
        };
        w.spectrum(&sp).unwrap();
    }
    w.close_spectra().unwrap();
    w.finish().unwrap()
}

/// A folder of the test with `good.mzML` (indexed) and `bad.mzML` (plain, with an accession that does not exist).
fn folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mzlab-validate-{}-{tag}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("good.mzML"), written(true)).unwrap();
    let mut bad = written(false);
    let at = bad.windows(10).position(|w| w == b"MS:1000285").unwrap();
    bad[at..at + 10].copy_from_slice(b"MS:1999285");
    std::fs::write(dir.join("bad.mzML"), bad).unwrap();
    dir
}

fn run(args: &[&str]) -> crate::Outcome {
    execute(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>())
}

#[test]
fn a_valid_file_exits_0_with_a_summary_and_no_line() {
    let dir = folder("ok");
    let o = run(&["file", "validate", dir.join("good.mzML").to_str().unwrap()]);
    assert_eq!((o.code, o.stdout.len()), (0, 0), "{}", o.stderr);
    assert!(
        o.stderr.contains(
            "good.mzML: valid (indexed, 2 spectra, 0 chromatograms, 0 errors, 0 warnings)"
        ),
        "{}",
        o.stderr
    );
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_broken_file_exits_1_with_one_line_per_problem() {
    let dir = folder("bad");
    let o = run(&["file", "validate", dir.join("bad.mzML").to_str().unwrap()]);
    assert_eq!(o.code, 1);
    let out = String::from_utf8(o.stdout).unwrap();
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 1, "{out}");
    assert!(
        lines[0].starts_with("error /mzML/run/spectrumList/spectrum[0]/cvParam[MS:1999285]"),
        "{out}"
    );
    assert!(
        lines[0].contains("accession: MS:1999285 is not a term"),
        "{out}"
    );
    assert!(o.stderr.contains("bad.mzML: INVALID"), "{}", o.stderr);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn several_files_prefix_each_line_and_json_is_one_document() {
    let dir = folder("many");
    let (g, b) = (dir.join("good.mzML"), dir.join("bad.mzML"));
    let (g, b) = (g.to_str().unwrap(), b.to_str().unwrap());
    let o = run(&["file", "validate", g, b]);
    assert_eq!(o.code, 1);
    assert!(String::from_utf8(o.stdout)
        .unwrap()
        .lines()
        .all(|l| l.starts_with("bad.mzML: error ")));
    let o = run(&["file", "validate", "--json", g, b]);
    let doc = mzlab_core::json::parse(&o.stdout).unwrap();
    assert!(o
        .stdout
        .starts_with(b"{\"schema\":\"mzml-validation/1\",\"files\":["));
    let v = doc.get("files").unwrap();
    assert_eq!(v.arr().len(), 2);
    assert_eq!(
        v.at(0).and_then(|f| f.get("valid")).and_then(|x| x.bool()),
        Some(true)
    );
    let bad = v.at(1).unwrap();
    assert_eq!(bad.get("valid").and_then(|x| x.bool()), Some(false));
    assert_eq!(
        bad.get("problems")
            .unwrap()
            .at(0)
            .and_then(|p| p.get("code"))
            .and_then(|c| c.str()),
        Some("accession")
    );
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn usage_errors_exit_2_and_unreadable_files_exit_4() {
    assert_eq!(run(&["file", "validate"]).code, 2);
    assert_eq!(run(&["file", "validate", "--nope", "x.mzML"]).code, 2);
    let o = run(&["file", "validate", "/no/such/file.mzML"]);
    assert_eq!(o.code, 4);
    assert!(o.stderr.contains("cannot be read"), "{}", o.stderr);
    let dir = std::env::temp_dir().join(format!("mzlab-validate-{}-dir", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let o = run(&["file", "validate", dir.to_str().unwrap()]);
    assert_eq!(
        (o.code, o.stdout.len()),
        (4, 0),
        "a folder is not a file that is invalid: {}",
        o.stderr
    );
    assert!(
        o.stderr.contains("cannot be read: a folder"),
        "{}",
        o.stderr
    );
    let h = run(&["file", "validate", "--help"]);
    assert_eq!(h.code, 0);
    assert!(String::from_utf8(h.stdout)
        .unwrap()
        .contains("usage: mzlab-cli file validate"));
}

fn gzip(xml: &[u8]) -> Vec<u8> {
    use flate2::{write::GzEncoder, Compression};
    use std::io::Write;

    let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
    encoder.write_all(xml).unwrap();
    encoder.finish().unwrap()
}

#[test]
fn gzip_validates_plain_and_indexed_xml_across_members() {
    let dir = tempfile::tempdir().unwrap();
    for (name, indexed) in [("plain.mzML.gz", false), ("index.MZML.GZ", true)] {
        let file = dir.path().join(name);
        let xml = written(indexed);
        let bytes = if indexed {
            [gzip(&xml[..7]), gzip(&xml[7..])].concat()
        } else {
            gzip(&xml)
        };
        std::fs::write(&file, bytes).unwrap();
        let o = run(&["file", "validate", file.to_str().unwrap(), "--json"]);
        assert_eq!(o.code, 0, "{}", o.stderr);
        let doc = mzlab_core::json::parse(&o.stdout).unwrap();
        let f = doc.get("files").unwrap().at(0).unwrap();
        assert_eq!(f.get("indexed").unwrap().bool(), Some(indexed));
        assert!(o.stderr.contains("2 spectra"));
    }
}

#[test]
fn gzip_preserves_index_checksum_findings() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("changed.mzML.gz");
    let mut xml = written(true);
    let tag = b"<fileChecksum>";
    let pos = xml.windows(tag.len()).position(|w| w == tag).unwrap() + tag.len();
    xml[pos] = if xml[pos] == b'0' { b'1' } else { b'0' };
    std::fs::write(&file, gzip(&xml)).unwrap();
    let o = run(&["file", "validate", file.to_str().unwrap()]);
    assert_eq!(o.code, 1);
    assert!(String::from_utf8(o.stdout)
        .unwrap()
        .contains("index.checksum"));
}

#[test]
fn gzip_damage_is_unreadable_and_keeps_other_results() {
    let dir = tempfile::tempdir().unwrap();
    let good = dir.path().join("good.mzML");
    let bad = dir.path().join("bad.mzML.gz");
    let xml = written(true);
    std::fs::write(&good, &xml).unwrap();
    let z = gzip(&xml);
    let mut crc = z.clone();
    crc[z.len() - 8] ^= 1;
    for bytes in [
        z[..7].to_vec(),
        z[..z.len() / 2].to_vec(),
        z[..z.len() - 1].to_vec(),
        crc,
        [z.clone(), gzip(b"")[..12].to_vec()].concat(),
        [gzip(b"<a></b>"), z[..7].to_vec()].concat(),
    ] {
        std::fs::write(&bad, bytes).unwrap();
        let o = run(&[
            "file",
            "validate",
            "--json",
            bad.to_str().unwrap(),
            good.to_str().unwrap(),
        ]);
        assert_eq!(o.code, 4, "{}", o.stderr);
        assert!(o.stderr.contains("bad.mzML.gz: cannot be read"));
        let doc = mzlab_core::json::parse(&o.stdout).unwrap();
        assert_eq!(doc.get("error_key").unwrap().str(), Some("err.cli.file"));
        let files = doc.get("report").unwrap().get("files").unwrap();
        assert_eq!(files.arr().len(), 1);
        assert_eq!(
            files.at(0).unwrap().get("file").unwrap().str(),
            Some("good.mzML")
        );
    }
}

#[test]
fn gzip_event_budget_retains_both_neighbors_and_resets_between_events() {
    // Exercise the production path with a small budget, below Tee's read-ahead.
    let dir = tempfile::tempdir().unwrap();
    let path = |name: &str| dir.path().join(name).to_str().unwrap().to_owned();
    let plain = path("plain.mzML");
    let bad = path("oversize.mzML.gz");
    let good = path("many.mzML.gz");
    let limit = 4096;
    let mut xml = written(false);
    let comment = format!("<!--{}-->", "x".repeat(limit - 7));
    for _ in 0..64 {
        xml.extend_from_slice(comment.as_bytes());
    }
    std::fs::write(&good, gzip(&xml)).unwrap();
    let at_limit = xml.clone();
    xml.extend_from_slice(format!("<!--{}-->", "x".repeat(limit - 6)).as_bytes());
    std::fs::write(&plain, &xml).unwrap();
    // A 4097-byte event is valid at the production limit but exceeds the
    // injected budget for both formats. Keep both neighbors at the boundary.
    assert_eq!(run(&["file", "validate", &plain]).code, 0);
    let over = crate::validate::run_with_limit([plain.clone()].into_iter(), limit);
    assert_eq!(over.code, 4);
    assert!(over.stderr.contains("XML event or text exceeds"));
    std::fs::write(&plain, at_limit).unwrap();
    for bytes in [
        gzip(&xml),
        gzip(&vec![b'x'; limit * 8]),
        gzip(&[b"<mzML a=\"".as_slice(), &vec![b'x'; limit * 8]].concat()),
        gzip(
            format!(
                "<mzML><binary>{0}<!--split-->{0}</binary></mzML>",
                "x".repeat(limit / 2 + 1)
            )
            .as_bytes(),
        ),
    ] {
        std::fs::write(&bad, bytes).unwrap();
        let args = ["--json", &plain, &bad, &good]
            .into_iter()
            .map(str::to_owned);
        let out = crate::validate::run_with_limit(args, limit);
        assert_eq!(out.code, 4, "{}", out.stderr);
        assert!(
            out.stderr.contains("XML event or text exceeds"),
            "{}",
            out.stderr
        );
        let doc = mzlab_core::json::parse(&out.stdout).unwrap();
        let files = doc.get("files").unwrap();
        assert_eq!(files.arr().len(), 2);
        for (i, name) in ["plain.mzML", "many.mzML.gz"].iter().enumerate() {
            let file = files.at(i).unwrap();
            assert_eq!(file.get("file").unwrap().str(), Some(*name));
            assert_eq!(file.get("valid").unwrap().bool(), Some(true));
        }
    }
}

#[test]
fn plain_binary_budget_preserves_neighbors() {
    let dir = tempfile::tempdir().unwrap();
    let path = |name: &str| dir.path().join(name).to_str().unwrap().to_owned();
    let first = path("first.mzML");
    let bad = path("oversize.mzML");
    let last = path("last.mzML.gz");
    let limit = 4096;
    let xml = written(false);
    std::fs::write(&first, &xml).unwrap();
    std::fs::write(&last, gzip(&xml)).unwrap();
    for field in [
        format!("<![CDATA[{}]]>", "A".repeat(limit + 1)),
        "&#65;".repeat(limit + 1),
        format!("<![CDATA[{0}]]>&#65;{0}", "A".repeat(limit / 2)),
    ] {
        std::fs::write(&bad, format!("<mzML><binary>{field}</binary></mzML>")).unwrap();
        let args = ["--json", &first, &bad, &last]
            .into_iter()
            .map(str::to_owned);
        let out = crate::validate::run_with_limit(args, limit);
        assert_eq!(out.code, 4, "{}", out.stderr);
        assert!(
            out.stderr.contains("XML event or text exceeds"),
            "{}",
            out.stderr
        );
        let doc = mzlab_core::json::parse(&out.stdout).unwrap();
        let files = doc.get("files").unwrap();
        assert_eq!(files.arr().len(), 2);
        for (i, name) in ["first.mzML", "last.mzML.gz"].iter().enumerate() {
            let file = files.at(i).unwrap();
            assert_eq!(file.get("file").unwrap().str(), Some(*name));
            assert_eq!(file.get("valid").unwrap().bool(), Some(true));
        }
    }
}
