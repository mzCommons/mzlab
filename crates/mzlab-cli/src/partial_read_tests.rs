//! The reading commands on a cut file: exit 3, the answer whole on stdout, and `file info` names the counts in the `partial` key of the sample.
use mzlab_core::json::parse;

use crate::convert_fixtures::{folder, mzxml};
use crate::extract::tests::run;
use crate::flow_run_tests::p;

/// A cut mzXML and the same file whole, in a new folder: (folder, cut, whole).
fn files(tag: &str) -> (std::path::PathBuf, String, String) {
    let dir = folder(tag);
    let o = mzxml::Opz {
        zlib: false,
        ..mzxml::FLAT
    };
    let whole = mzxml::mzxml(&mzxml::run(), o);
    let (cut, full) = (dir.join("cut.mzXML"), dir.join("whole.mzXML"));
    std::fs::write(&cut, &whole[..whole.len() / 2]).unwrap();
    std::fs::write(&full, &whole).unwrap();
    (dir.clone(), p(&cut).to_string(), p(&full).to_string())
}

/// The `partial` member of the first sample of a `file info` answer.
fn partial_of(stdout: &[u8]) -> Option<(f64, f64, String)> {
    let doc = parse(stdout).unwrap();
    let s = doc.get("files")?.arr()[0].get("samples")?.arr()[0].clone();
    let p = s.get("partial")?;
    let n = |k: &str| p.get(k).and_then(|v| v.f64()).unwrap();
    Some((n("declared"), n("read"), p.get("cause")?.str()?.to_string()))
}

/// Lost detectors and damaged chromatograms come back from the sidecar, alone and beside other losses.
#[test]
fn lost_detectors_come_back_from_the_cache_sidecar() {
    use crate::partial_read::{from_text, to_text, Partial};
    use mzlab_core::readers::Losses;
    for lost in [
        Losses::complete(400).with_detectors(2),
        Losses::complete(400).with_headers(7).with_detectors(1),
        Losses::of(400, 390, "warn.file.truncated").with_detectors(1),
        Losses::complete(400).with_traces(3),
        Losses::complete(400).with_cut_end(true),
        Losses::of(400, 399, "warn.agilent.damaged").with_traces(1),
    ] {
        let p = Partial {
            declared: lost.declared,
            read: lost.read,
            cause: lost.cause.to_string(),
            losses: lost,
            message: String::new(),
            printed: false,
        };
        let back = from_text(&to_text(Some(&p))).unwrap().partial.unwrap();
        assert_eq!((back.losses, back.cause.as_str()), (lost, lost.cause));
    }
    assert!(from_text("10\n10\nwarn.raw.detectorLost\n0 0 x\n").is_none());
}

/// `file info` on a cut file exits 3 and says the counts as `partial`; the whole file exits 0 and has no such key.
#[test]
fn file_info_on_a_cut_file_exits_3_with_its_counts() {
    let (dir, cut, full) = files("info");
    let o = run(&["file", "info", &cut]);
    assert_eq!(o.code, 3, "{}", o.stderr);
    let (declared, read, cause) = partial_of(&o.stdout)
        .unwrap_or_else(|| panic!("partial: {}", String::from_utf8_lossy(&o.stdout)));
    assert!(read < declared && cause == "warn.file.truncated");
    let o = run(&["file", "info", &full]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(partial_of(&o.stdout).is_none());
    let _ = std::fs::remove_dir_all(dir);
}

/// Each cut file has its line; what the cause means and what to do is said once, in the words of the page.
#[test]
fn two_cut_files_have_a_line_each_and_one_hint() {
    let (dir, cut, _) = files("hint");
    let second = dir.join("cut2.mzXML");
    std::fs::copy(&cut, &second).unwrap();
    let o = run(&["file", "info", &cut, p(&second)]);
    assert_eq!(o.code, 3, "{}", o.stderr);
    let what = crate::error_text::catalog_text("warn.file.truncated").unwrap();
    let lines = |start: &str| o.stderr.lines().filter(|l| l.starts_with(start)).count();
    assert_eq!(lines("warning: warn.file.truncated: "), 2, "{}", o.stderr);
    assert_eq!(lines(&format!("hint: {what}")), 1, "{}", o.stderr);
    let _ = std::fs::remove_dir_all(dir);
}

/// An empty file no reader takes by its name is said to be empty, not of a type not accepted.
#[test]
fn an_empty_file_of_an_unclaimed_name_is_said_empty() {
    let dir = folder("empty");
    let file = dir.join("run.xml");
    std::fs::write(&file, b"").unwrap();
    let o = run(&["file", "info", p(&file)]);
    assert_eq!(o.code, 4, "{}", o.stderr);
    assert!(o.stderr.contains("(err.file.empty)"), "{}", o.stderr);
    let _ = std::fs::remove_dir_all(dir);
}

/// The other reading commands exit 3 too, and an index served from the cache says the same as the one built.
#[test]
fn spectrum_and_trace_commands_exit_3_on_a_cut_file_with_and_without_the_cache() {
    let (dir, cut, _) = files("others");
    let cache = p(&dir.join("cache")).to_string();
    for args in [
        vec!["spectrum", "list", &cut],
        vec!["spectrum", "get", &cut, "--scan", "1"],
        vec!["trace", "xic", &cut, "--mz", "100", "--da", "1"],
        vec!["peak", "qc", &cut, "--mz", "100", "--rt", "1", "--da", "1"],
        vec!["--cache", &cache, "file", "info", &cut],
        vec!["--cache", &cache, "file", "info", &cut],
    ] {
        let o = run(&args);
        assert_eq!(o.code, 3, "{args:?}: {}", o.stderr);
        assert!(!o.stdout.is_empty(), "{args:?}");
        if args[0] == "--cache" {
            let (declared, read, _) = partial_of(&o.stdout)
                .unwrap_or_else(|| panic!("{args:?}: {}", String::from_utf8_lossy(&o.stdout)));
            assert!(read < declared, "{args:?}");
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// An index made by `file index` (which reads no loss itself) still gives exit 3 to the next read, and an uncached read says the counts on stderr.
#[test]
fn an_index_made_by_file_index_keeps_its_partial_record_and_an_uncached_read_says_the_counts() {
    let (dir, cut, _) = files("warm");
    let cache = p(&dir.join("cache")).to_string();
    let o = run(&["--cache", &cache, "file", "index", &cut]);
    assert!(o.code == 0 || o.code == 3, "{}", o.stderr);
    let o = run(&["--cache", &cache, "file", "info", &cut]);
    assert_eq!(o.code, 3, "{}", o.stderr);
    assert!(partial_of(&o.stdout).is_some());
    let o = run(&["spectrum", "list", &cut]);
    assert_eq!(o.code, 3, "{}", o.stderr);
    assert!(o.stderr.contains("warn.file.truncated"), "{}", o.stderr);
    let _ = std::fs::remove_dir_all(dir);
}

/// `file info` carries `read_report` (read-report/1): a cut file reads in part (cached or not), the whole file reads 100 % and is complete.
#[test]
fn file_info_carries_the_read_report_of_a_cut_and_a_whole_file() {
    let (dir, cut, full) = files("report");
    let cache = p(&dir.join("cache")).to_string();
    let report = |args: &[&str]| {
        let o = run(args);
        let doc = parse(&o.stdout).unwrap();
        doc.get("files").unwrap().arr()[0]
            .get("samples")
            .unwrap()
            .arr()[0]
            .get("read_report")
            .cloned()
            .unwrap_or_else(|| panic!("{}", String::from_utf8_lossy(&o.stdout)))
    };
    for args in [
        vec!["file", "info", &cut],
        vec!["--cache", &cache, "file", "info", &cut],
        vec!["--cache", &cache, "file", "info", &cut],
    ] {
        let r = report(&args);
        assert_eq!(r.get("schema").and_then(|v| v.str()), Some("read-report/1"));
        assert_eq!(r.get("complete").and_then(|v| v.bool()), Some(false));
        let pct = r.get("read_percent").and_then(|v| v.f64()).unwrap();
        assert!(pct > 0.0 && pct < 100.0, "{args:?}: {pct}");
        let state = r.get("parts").unwrap().arr()[0]
            .get("state")
            .and_then(|v| v.str());
        assert_eq!(state, Some("skipped"), "{args:?}");
    }
    let r = report(&["file", "info", &full]);
    assert_eq!(r.get("complete").and_then(|v| v.bool()), Some(true));
    assert_eq!(r.get("read_percent").and_then(|v| v.f64()), Some(100.0));
    let _ = std::fs::remove_dir_all(dir);
}

/// Every cause a reader gives survives the sidecar of a cached index: the cause a second read reports is the one the first read named (a cause the list of
/// `static_cause` lacked read back as a cut file, `warn.file.truncated`).
#[test]
fn every_cause_of_a_reader_comes_back_from_the_cache_sidecar() {
    use crate::partial_read::{from_text, static_cause, to_text, Partial};
    use mzlab_core::readers::{Losses, EVENTS_REFUSED, RECORD_WIDTH};
    for cause in [
        EVENTS_REFUSED,
        RECORD_WIDTH,
        "warn.wiff.damaged",
        "warn.file.truncated",
    ] {
        let lost = Losses::of(10, 4, static_cause(cause));
        let p = Partial {
            declared: 10,
            read: 4,
            cause: cause.to_string(),
            losses: lost,
            message: String::new(),
            printed: false,
        };
        let back = from_text(&to_text(Some(&p))).unwrap().partial.unwrap();
        assert_eq!((back.cause.as_str(), back.losses.cause), (cause, cause));
    }
    assert_eq!(static_cause("warn.not.known"), "warn.file.truncated");
}

/// A read of whole spectra with damaged headers (and one with damaged chromatograms) comes back from the sidecar of a cached index with its counts and its
/// line: the second read says the same as the first (`tools/recovery_cases.py` case J1 found a cached `file info` that said "complete").
#[test]
fn the_damaged_headers_of_a_read_come_back_from_the_cache_sidecar() {
    use crate::partial_read::{from_text, restore, since, to_text, Partial};
    use mzlab_core::readers::{Losses, HEADER_DAMAGED};
    let lost = Losses::complete(400).with_headers(64);
    let p = Partial {
        declared: 400,
        read: 400,
        cause: lost.cause.to_string(),
        losses: lost,
        message: String::new(),
        printed: false,
    };
    assert_eq!(p.cause, HEADER_DAMAGED);
    let text = to_text(Some(&p));
    let back = from_text(&text).unwrap().partial.unwrap();
    assert_eq!(
        (back.losses.headers, back.losses.cause),
        (64, HEADER_DAMAGED)
    );
    let n = crate::partial_read::count();
    restore(back, "a.raw", false);
    let said = since(n).pop().unwrap().message;
    assert_eq!(said, lost.report(std::path::Path::new("a.raw")).unwrap());
    assert!(said.ends_with("damaged headers: 64"), "{said}");
    // a sidecar of the old form (three lines) still reads, and a fourth line that is no pair is none
    assert!(from_text("10\n4\nwarn.file.truncated\n").is_some());
    assert!(from_text("10\n4\nwarn.file.truncated\nx\n").is_none());
}

/// A run header made again from the scan index and a recalibration that cannot be used keep their own cause in the sidecar: the second read names what
/// the first one did.
#[test]
fn a_cause_without_missing_scans_comes_back_from_the_cache_sidecar() {
    use crate::partial_read::{from_text, to_text, Partial};
    use mzlab_core::readers::{
        Losses, AGILENT_MASS_CAL, BRUKER_RECALIBRATION, HEADER_REBUILT, SETTINGS_CUT,
    };
    let whole = Losses::complete(400);
    for (lost, cause) in [
        (whole.with_rebuilt_header(true), HEADER_REBUILT),
        (whole.with_lost_recalibration(true), BRUKER_RECALIBRATION),
        (whole.with_other_mz(AGILENT_MASS_CAL), AGILENT_MASS_CAL),
        (whole.with_settings_cut(true), SETTINGS_CUT),
    ] {
        assert!(lost.partial());
        let p = Partial {
            declared: lost.declared,
            read: lost.read,
            cause: lost.cause.to_string(),
            losses: lost,
            message: String::new(),
            printed: false,
        };
        let back = from_text(&to_text(Some(&p))).unwrap().partial.unwrap();
        assert_eq!((back.losses, back.losses.cause), (lost, cause));
    }
}

fn check_raw_partial(path: &str, cache: &str) {
    let (declared, read, cause) = partial_of(&run(&["file", "info", path]).stdout).unwrap();
    assert!(read > 0. && read < declared);
    for args in [
        vec!["raw", "info", path, "--probe", "3"],
        vec!["raw", "info", path, "--json", "--cache", cache],
        vec!["raw", "info", path, "--json", "--cache", cache],
    ] {
        let o = run(&args);
        assert_eq!(o.code, 0, "{}", o.stderr);
        let doc = parse(&o.stdout).unwrap();
        let sample = &doc.get("files").unwrap().arr()[0]
            .get("samples")
            .unwrap()
            .arr()[0];
        assert_eq!(sample.get("n_scans").unwrap().f64(), Some(read));
        let lost: Vec<_> = doc
            .get("warnings")
            .unwrap()
            .arr()
            .iter()
            .filter(|w| w.get("key").and_then(|v| v.str()) == Some(cause.as_str()))
            .collect();
        assert_eq!(lost.len(), 1, "{args:?}");
        let params = lost[0].get("params").unwrap();
        assert_eq!(params.get("read").unwrap().f64(), Some(read));
        assert_eq!(params.get("declared").unwrap().f64(), Some(declared));
        assert!(o.stderr.contains(&cause) || path.ends_with(".mzML"));
    }
}

#[test]
fn raw_info_keeps_partial_mzxml_and_mzml_counts() {
    let (dir, cut, full) = files("raw_partial");
    let cache = dir.join("cache");
    check_raw_partial(&cut, p(&cache));
    let mzml = dir.join("cut.mzML");
    let data = crate::tests::mzml(10.);
    std::fs::write(&mzml, &data[..data.len() / 2]).unwrap();
    check_raw_partial(p(&mzml), p(&cache));
    let complete = run(&["raw", "info", &full]);
    assert_eq!(complete.code, 0);
    assert!(!String::from_utf8_lossy(&complete.stdout).contains("warn.file.truncated"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn raw_info_refuses_an_incomplete_andi_and_an_mgf_without_peaks() {
    use crate::convert_fixtures::andi;
    let dir = folder("raw_rejected");
    let cdf = andi::andi_ms(&andi::FLAT_RUN);
    for (name, data) in [
        ("cut.cdf", &cdf[..cdf.len() / 2]),
        ("none.mgf", b"BEGIN IONS\nPEPMASS=200\n".as_slice()),
    ] {
        let path = dir.join(name);
        std::fs::write(&path, data).unwrap();
        for cmd in ["file", "raw"] {
            let o = run(&[cmd, "info", p(&path), "--json"]);
            assert_ne!(o.code, 0, "{cmd} {name}");
            assert!(
                String::from_utf8_lossy(&o.stdout).contains("error"),
                "{cmd} {name}"
            );
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[allow(unexpected_cfgs)]
#[path = "../../mzlab-core/tests/agilent_synth/mod.rs"]
mod agilent_synth;

#[test]
fn raw_info_keeps_partial_agilent_counts() {
    let dir = folder("raw_partial_agilent");
    let sample = dir.join("sample.D");
    let data = sample.join("AcqData");
    std::fs::create_dir_all(&data).unwrap();
    let (index, peaks) = agilent_synth::encode(&agilent_synth::sample());
    std::fs::write(data.join("MSScan.bin"), index).unwrap();
    std::fs::write(data.join("MSPeak.bin"), &peaks[..peaks.len() - 10]).unwrap();
    check_raw_partial(p(&sample), p(&dir.join("cache")));
    let _ = std::fs::remove_dir_all(dir);
}

/// The members of an archive that are missing or damaged come back from the sidecar too.
#[test]
fn a_damaged_archive_comes_back_from_the_cache_sidecar() {
    use crate::partial_read::{from_text, to_text, Partial};
    use mzlab_core::readers::{Losses, CHECKSUM};
    let lost = Losses::complete(4).with_members(2, CHECKSUM);
    let p = Partial {
        declared: lost.declared,
        read: lost.read,
        cause: lost.cause.to_string(),
        losses: lost,
        message: String::new(),
        printed: false,
    };
    let back = from_text(&to_text(Some(&p))).unwrap().partial.unwrap();
    assert_eq!(back.losses, lost);
}

/// A `raw` command on a cut file answers with exit 0 and says the loss in `warnings` and on stderr: from the scans, from a new index and from a reused one.
#[test]
fn the_raw_commands_say_that_a_file_is_cut() {
    let (dir, cut, full) = files("cli-partial-raw");
    let cache = p(&dir.join("cache")).to_string();
    let commands: [&[&str]; 7] = [
        &["xic", "FILE", "--mz", "110", "--rt", "0.1,0.2"],
        &["ms2", "list", "FILE"],
        &["scan", "FILE", "--rt", "0.1,0.2"],
        &["isotopes", "FILE", "--mz", "110", "--rt", "0.1,0.2"],
        &["companions", "FILE", "--mz", "110", "--rt", "0.1,0.2"],
        &["where", "FILE", "--mz", "110"],
        &["mdf", "FILE", "--md", "0-0.9"],
    ];
    for c in commands {
        for cached in [false, true, true] {
            let ask = |file: &str| {
                let mut a = vec!["raw"];
                a.extend(c.iter().map(|&w| if w == "FILE" { file } else { w }));
                if cached {
                    a.extend(["--cache", &cache]);
                }
                let o = run(&a);
                assert_eq!(o.code, 0, "{c:?} cached {cached}: {}", o.stderr);
                let doc = parse(&o.stdout).unwrap();
                let keys: Vec<String> = doc
                    .get("warnings")
                    .unwrap()
                    .arr()
                    .iter()
                    .filter_map(|w| Some(w.get("key")?.str()?.to_string()))
                    .collect();
                (keys, o.stderr)
            };
            let (keys, err) = ask(&cut);
            let said = keys.iter().filter(|k| *k == "warn.file.truncated").count();
            assert_eq!(said, 1, "{c:?} cached {cached}: {keys:?}");
            assert_eq!(
                err.matches("cut.mzXML: ").count(),
                1,
                "{c:?} cached {cached}: {err}"
            );
            let (keys, err) = ask(&full);
            assert!(!keys.iter().any(|k| k == "warn.file.truncated"), "{keys:?}");
            assert!(!err.contains("warning"), "{c:?}: {err}");
        }
    }
    std::fs::remove_dir_all(&dir).ok();
}

/// A run of traces only (no spectrum, two total ion chromatograms), whole or with one NaN in the second trace: no spectrum is spoken of.
#[test]
fn a_file_of_traces_only_is_told_of_its_chromatograms_not_of_spectra() {
    let dir = folder("traces");
    let text = |v: &[f64]| {
        crate::convert_fixtures::b64(&v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>())
    };
    let array = |acc: &str, v: &[f64]| {
        format!(
            r#"<binaryDataArray><cvParam accession="MS:1000523"/><cvParam accession="MS:1000576"/><cvParam accession="{acc}"/><binary>{}</binary></binaryDataArray>"#,
            text(v)
        )
    };
    let trace = |i: usize, y: &[f64]| {
        format!(
            r#"<chromatogram index="{i}" id="TIC{i}" defaultArrayLength="4"><cvParam accession="MS:1000235"/><binaryDataArrayList count="2">{}{}</binaryDataArrayList></chromatogram>"#,
            array("MS:1000595", &[0.0, 0.5, 1.0, 1.5]),
            array("MS:1000515", y)
        )
    };
    for (name, second, code) in [("whole.mzML", 6.0, 0), ("damaged.mzML", f64::NAN, 3)] {
        let file = dir.join(name);
        let mzml = format!(
            r#"<mzML><run><chromatogramList count="2">{}{}</chromatogramList></run></mzML>"#,
            trace(0, &[5.0, 6.0, 7.0, 8.0]),
            trace(1, &[5.0, second, 7.0, 8.0])
        );
        std::fs::write(&file, mzml).unwrap();
        let o = run(&["file", "info", p(&file)]);
        assert_eq!(o.code, code, "{name}: {}", o.stderr);
        let doc = parse(&o.stdout).unwrap();
        let sample = doc.get("files").unwrap().arr()[0]
            .get("samples")
            .unwrap()
            .arr()[0]
            .clone();
        let report = sample.get("read_report").unwrap();
        let parts: Vec<&str> = (report.get("parts").unwrap().arr().iter())
            .map(|x| x.get("part").unwrap().str().unwrap())
            .collect();
        assert!(!parts.contains(&"spectra"), "{name}: {parts:?}");
        assert!(!o.stderr.contains("spectra"), "{name}: {}", o.stderr);
        let what = crate::error_text::catalog_text("warn.file.damagedTrace").unwrap();
        let hinted = o.stderr.contains(&format!("hint: {what}"));
        assert_eq!(hinted, code == 3, "{name}: {}", o.stderr);
    }
    let _ = std::fs::remove_dir_all(dir);
}
