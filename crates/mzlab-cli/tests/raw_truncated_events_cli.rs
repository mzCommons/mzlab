//! `mzlab-cli spectrum list --json` and `mzlab-cli file info --json` on a truncated 1:1-event Thermo `.raw` (`#4932`):
//! must report the kept scans with their exact MS1/MS2 levels, filters, precursors, and high-resolution analyzer instead of scrambling `ScanEvents`.
#![allow(clippy::indexing_slicing, clippy::unwrap_used)]

#[path = "shared/cli_at.rs"]
mod cli_at;

use cli_at::cli;

use mzlab_rawsynth::{
    Checksum, Event, FtPacket, IndexRow, Instrument, MsTail, RawWriter, PAST_THE_END,
};

const B_COEF: f64 = 4.0e12;
const LOW: f64 = 100.0;
const HIGH: f64 = 1500.0;

/// A v66 Orbitrap `.raw`: 6 declared 1:1 scan events (cycle MS1, MS2, MS2) with index entries `keep..6` past the end of the file.
fn build_v66_raw(keep: usize) -> Vec<u8> {
    let precs = [
        None,
        Some(310.25),
        Some(420.50),
        None,
        Some(530.75),
        Some(640.00),
    ];
    let mut f = RawWriter::memory(66, "synthetic");
    let mut ms = f.ms();
    for (k, &prec) in precs.iter().enumerate() {
        let centroids = match prec {
            Some(p) => vec![(120.0, 400.0), ((p as f32) * 0.6, 800.0)],
            None => vec![(310.25, 1000.0), (420.50, 1200.0)],
        };
        let resolution = if prec.is_some() { 30_000.0 } else { 120_000.0 };
        let p = FtPacket {
            low: LOW as f32,
            high: HIGH as f32,
            resolutions: vec![resolution; centroids.len()],
            centroids,
            // the second peak of each scan is flagged as an exception
            descriptors: vec![0, 1 | 1 << 20],
            noise: (0..4)
                .map(|k| [200.0 + 100.0 * k as f32, 50.0, 5.0])
                .collect(),
            ..FtPacket::default()
        };
        let (tic, base_intensity, base_mz) = p.stats();
        let high = prec.map_or(HIGH, |p| p + 10.0);
        let index_offset = (k >= keep).then_some(PAST_THE_END);
        let row = IndexRow {
            rt: 0.05 * (k + 1) as f64,
            tic,
            base_intensity,
            base_mz,
            low: LOW,
            high,
            event_number: (k % 3) as u16 + 1,
            index_offset,
        };
        ms.scan(&p.bytes(), row).unwrap();
    }
    let event = |k: usize| match precs[k] {
        Some(p) => Event::ftms_ms2(p, LOW, p + 10.0, B_COEF).v66(),
        None => Event::ftms_full(false, LOW, HIGH, B_COEF).v66(),
    };
    let tail = MsTail {
        schema: &[],
        instrument: Instrument::EXPLORIS,
        times: (0.0, 0.3),
        mass: (LOW, HIGH),
    };
    ms.finish(&tail, event, |_| Vec::new()).unwrap();
    f.bytes_with(None, Checksum::Right)
}

#[test]
fn cli_spectrum_list_and_file_info_preserve_events_on_truncated_raw() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let p = d.join("trunc.raw");
    std::fs::write(&p, build_v66_raw(5)).unwrap();

    let list_out = cli(&["spectrum", "list", p.to_str().unwrap(), "--json"], d);
    assert_eq!(
        list_out.status.code(),
        Some(3), // a cut file: the answer is whole, the exit says partial
        "{}",
        String::from_utf8_lossy(&list_out.stderr)
    );
    let list: serde_json::Value = serde_json::from_slice(&list_out.stdout).unwrap();
    let scans = list["scans"].as_array().unwrap();
    assert_eq!(scans.len(), 4);
    assert_eq!(scans[0]["ms_level"], 1);
    assert_eq!(scans[1]["ms_level"], 2);
    assert_eq!(scans[1]["precursor_mz"], 310.25);
    assert_eq!(scans[2]["ms_level"], 2);
    assert_eq!(scans[2]["precursor_mz"], 420.5);
    assert_eq!(scans[3]["ms_level"], 1);
    assert!(scans[3]["precursor_mz"].is_null());

    let info_out = cli(&["file", "info", p.to_str().unwrap(), "--json"], d);
    assert_eq!(
        info_out.status.code(),
        Some(3),
        "{}",
        String::from_utf8_lossy(&info_out.stderr)
    );
    let info: serde_json::Value = serde_json::from_slice(&info_out.stdout).unwrap();
    let items = info["files"][0]["samples"][0]["items"]["items"]
        .as_array()
        .unwrap();
    assert!(items.iter().all(|it| it["hr"] == true), "{info}");
    assert!(
        items.iter().any(|it| it["info"]["scan_names"]
            .as_array()
            .is_some_and(|n| n.iter().any(|v| v == "Full ms"))),
        "{info}"
    );
    assert!(
        items.iter().any(|it| it["info"]["scan_names"]
            .as_array()
            .is_some_and(|n| n.iter().any(|v| v == "Full ms2"))),
        "{info}"
    );
}

#[test]
fn cli_spectrum_header_writes_what_the_instrument_said_of_the_peaks_only_on_request() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("x.raw"), build_v66_raw(6)).unwrap();
    let ask = |more: &[&str]| {
        let o = cli(
            &[&["spectrum", "header", "x.raw", "--scan", "1"], more].concat(),
            dir.path(),
        );
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        serde_json::from_slice::<serde_json::Value>(&o.stdout).unwrap()
    };
    let (plain, full) = (ask(&[]), ask(&["--resolutions"]));
    assert!(plain.get("peak_resolution").is_none(), "{plain}");
    assert!(plain.get("peak_flags").is_none(), "{plain}");
    assert_eq!(plain["pairs"], full["pairs"]);
    let r = &full["peak_resolution"];
    let n = r["mz"].as_array().unwrap().len();
    assert!(n > 0, "{full}");
    assert_eq!(r["resolution"].as_array().unwrap().len(), n);
    assert_eq!(
        full["peak_flags"],
        serde_json::json!({"mz": [420.5], "flags": ["exception"]})
    );
}
