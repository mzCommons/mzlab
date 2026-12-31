//! `mzlab-cli file convert` on a cut file: it is written with the scans it holds, with exit code 3, a warning line naming the counts,
//! and `conversion/1` of the report saying them; the whole file is not partial.
use mzlab_core::json::parse;

use super::convert;
use crate::convert_fixtures::folder;
use crate::flow_run_tests::p;

/// An mzXML cut in half is written with the scans it holds: code 3, a warning line with the counts, and `conversion/1` of the report says them.
#[test]
fn a_cut_file_is_written_with_code_3_and_its_counts() {
    use crate::convert_fixtures::mzxml;
    let dir = folder("cut");
    let src = dir.join("in");
    std::fs::create_dir_all(&src).unwrap();
    let o = mzxml::Opz {
        zlib: false,
        ..mzxml::FLAT
    };
    let whole = mzxml::mzxml(&mzxml::run(), o);
    std::fs::write(src.join("t.mzXML"), &whole[..whole.len() / 2]).unwrap();
    let (out, report) = (dir.join("out"), dir.join("r.json"));
    let o = convert(&[p(&src), "--out", p(&out), "--report", p(&report)]);
    assert_eq!(o.code, 3, "{}", o.stderr);
    assert!(o.stderr.contains("warning: ") && o.stderr.contains("partial read, "));
    let r = parse(&std::fs::read(&report).unwrap()).unwrap();
    let conv = r.get("items").unwrap().arr()[0]
        .get("conversion")
        .expect("conversion");
    let n = |k: &str| conv.get(k).and_then(|v| v.f64()).unwrap();
    assert_eq!(conv.get("partial").and_then(|v| v.bool()), Some(true));
    assert!(n("read") < n("declared"), "{}", o.stderr);
    assert!(o.stderr.contains(&format!(
        "partial read, {} of {} scans (warn.file.truncated)",
        n("read"),
        n("declared")
    )));
    let rr = r.get("items").unwrap().arr()[0].get("read_report").unwrap();
    assert_eq!(
        rr.get("schema").and_then(|v| v.str()),
        Some("read-report/1")
    );
    assert_eq!(rr.get("complete").and_then(|v| v.bool()), Some(false));
    // the whole file is not partial
    std::fs::write(src.join("t.mzXML"), &whole).unwrap();
    let o = convert(&[p(&src), "--out", p(&out), "--report", p(&report), "--fresh"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let r = parse(&std::fs::read(&report).unwrap()).unwrap();
    let rr = r.get("items").unwrap().arr()[0].get("read_report").unwrap();
    assert_eq!(rr.get("read_percent").and_then(|v| v.f64()), Some(100.0));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A `.wiff.scan` with the marker of one scan block damaged (the synthetic `one` of `tools/wiff_riferimento.py`): the pair is written with the
/// other scans, code 3, and `conversion/1` names the cause `warn.wiff.damaged`. Skipped without python3 (`MZLAB_GOLDEN_STRICT=1` fails instead).
#[test]
fn a_damaged_scan_block_of_a_wiff_is_written_with_code_3_and_its_cause() {
    use std::path::Path;
    use std::process::Command;
    let dir = folder("danno");
    let src = dir.join("in");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let made = Command::new("python3")
        .arg(root.join("tools/wiff_riferimento.py"))
        .arg(&src)
        .output();
    if !made.is_ok_and(|o| o.status.success()) {
        assert!(
            std::env::var("MZLAB_GOLDEN_STRICT").is_err(),
            "python3 not available"
        );
        return eprintln!("SKIP a_damaged_scan_block: python3 not available");
    }
    let scan = src.join("one.wiff.scan");
    let mut b = std::fs::read(&scan).unwrap();
    // the first block starts 44 bytes after its index offset (0): its marker `fe ff ff ff`
    assert_eq!(b[44..48], [0xfe, 0xff, 0xff, 0xff]);
    b[44] = 0;
    std::fs::write(&scan, b).unwrap();
    let (out, report) = (dir.join("out"), dir.join("r.json"));
    let o = convert(&[
        p(&src.join("one.wiff")),
        "--out",
        p(&out),
        "--report",
        p(&report),
    ]);
    assert_eq!(o.code, 3, "{}", o.stderr);
    let r = parse(&std::fs::read(&report).unwrap()).unwrap();
    let conv = r.get("items").unwrap().arr()[0]
        .get("conversion")
        .expect("conversion");
    let n = |k: &str| conv.get(k).and_then(|v| v.f64()).unwrap();
    assert_eq!(
        (
            conv.get("partial").and_then(|v| v.bool()),
            conv.get("loss").and_then(|v| v.str())
        ),
        (Some(true), Some("warn.wiff.damaged"))
    );
    assert_eq!(n("declared") - n("read"), 1.0, "{}", o.stderr);
    assert!(o.stderr.contains("(warn.wiff.damaged)"), "{}", o.stderr);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The IDA pair `ida` of `tools/wiff_riferimento.py` (its index rows hold no point count): both samples are written whole, code 0, nothing partial.
/// Skipped without python3 (`MZLAB_GOLDEN_STRICT=1` fails instead).
#[test]
fn an_ida_wiff_is_written_whole_with_code_0() {
    let dir = folder("ida");
    let src = dir.join("in");
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let made = std::process::Command::new("python3")
        .arg(root.join("tools/wiff_riferimento.py"))
        .arg(&src)
        .output();
    if !made.is_ok_and(|o| o.status.success()) {
        assert!(
            std::env::var("MZLAB_GOLDEN_STRICT").is_err(),
            "python3 not available"
        );
        return eprintln!("SKIP an_ida_wiff: python3 not available");
    }
    let (out, report) = (dir.join("out"), dir.join("r.json"));
    let o = convert(&[
        p(&src.join("ida.wiff")),
        "--out",
        p(&out),
        "--report",
        p(&report),
    ]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let r = parse(&std::fs::read(&report).unwrap()).unwrap();
    for row in r.arr() {
        let conv = row.get("conversion").expect("conversion");
        let n = |k: &str| conv.get(k).and_then(|v| v.f64()).unwrap();
        assert_eq!(
            (conv.get("partial").and_then(|v| v.bool()), n("read")),
            (Some(false), 9.0),
            "{}",
            o.stderr
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[path = "convert_tests_centroids.rs"]
mod centroid_counts;

#[path = "convert_isolation_tests.rs"]
mod isolation;

#[path = "convert_wiff_cut_tests.rs"]
mod wiff_cut;

/// Scans written with a damaged header (`warn.raw.headerDamaged`) are all read, but the report of the file says the headers: not complete, a part for them.
#[test]
fn the_read_report_of_a_file_names_its_damaged_headers() {
    let lost = (40, 40, "warn.raw.headerDamaged".to_string(), 3, 0);
    let text = crate::convert_read_report::read_report((None, Some(&lost)), &[], 40);
    let rr = parse(text.as_bytes()).unwrap();
    assert_eq!(rr.get("complete").and_then(|v| v.bool()), Some(false));
    assert_eq!(rr.get("read_percent").and_then(|v| v.f64()), Some(100.0));
    let parts = rr.get("parts").unwrap().arr();
    assert_eq!(parts.len(), 2);
    assert_eq!(
        parts[1].get("detail").and_then(|v| v.str()),
        Some("damaged headers: 3 scans")
    );
    // no damaged header: the file is whole as before
    let whole = crate::convert_read_report::read_report((None, None), &[], 40);
    let rr = parse(whole.as_bytes()).unwrap();
    assert_eq!(rr.get("complete").and_then(|v| v.bool()), Some(true));
}

/// A read whose "damaged headers" stand for another calibration or a lost part says that, not that the headers are damaged.
#[test]
fn a_calibration_not_used_is_not_called_a_damaged_header() {
    use crate::partial_read::heads_said;
    let said = heads_said(mzlab_core::readers::BRUKER_RECALIBRATION, 8);
    assert_eq!(said, ", m/z of the acquisition calibration");
    assert!(!heads_said(mzlab_core::readers::START_DAMAGED, 8).contains("header"));
    assert_eq!(
        heads_said("warn.raw.headerDamaged", 3),
        ", 3 with a damaged header"
    );
    assert_eq!(heads_said("warn.raw.headerDamaged", 0), "");
}
