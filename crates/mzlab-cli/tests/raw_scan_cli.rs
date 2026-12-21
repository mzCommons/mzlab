//! `mzlab-cli raw info --tic --scan` through the real binary (RAW-SCAN-EARLY-CLI): the scan of each entry is the one the site and the app show
//! before the index exists, byte for byte: its head and points are `early_scan::bytes` of the reader for the same scan, at the apex of the TIC, by
//! number and at a time. Checked on the synthetic TSQ `.raw` of the readers tests (invented numbers) and, when the private data repository is there
//! (`MZLAB_DATI`), at the apex of every `.raw` it holds.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use mzlab_core::early_scan;
use mzlab_core::readers::{self, tic_ms1, FileSet, Limits, Member};

#[path = "../../../tools/dati_percorsi.rs"]
mod dati_percorsi;
#[path = "../../mzlab-lettori/tests/common/thermo.rs"]
mod thermo;

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mzlab-cli"))
        .args(args)
        .output()
        .unwrap()
}

fn set(p: &Path) -> FileSet {
    FileSet {
        members: vec![Member {
            name: p.file_name().unwrap().to_string_lossy().into_owned(),
            dim: std::fs::metadata(p).unwrap().len(),
            data: Box::new(std::fs::File::open(p).unwrap()),
            sha1: Some(String::new()),
        }],
    }
}

/// What a scan says, comparable bit for bit: its `early_scan/1` head, then the bits of its m/z and of its intensities.
type Said = (serde_json::Value, Vec<u64>, Vec<u64>);

/// The `scan` member of an entry as [`Said`].
fn said(scan: &serde_json::Value) -> Said {
    let mut head = scan.clone();
    let bits = |v: serde_json::Value| -> Vec<u64> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_f64().unwrap().to_bits())
            .collect()
    };
    let o = head.as_object_mut().unwrap();
    let (mz, int) = (o.remove("mz").unwrap(), o.remove("intensity").unwrap());
    (head, bits(mz), bits(int))
}

/// The bytes of `early_scan::bytes` as [`Said`].
fn said_bytes(b: &[u8]) -> Said {
    let n = u32::from_le_bytes(b[..4].try_into().unwrap()) as usize;
    let head: serde_json::Value = serde_json::from_slice(&b[4..4 + n]).unwrap();
    let vals: Vec<u64> = b[4 + n..]
        .chunks_exact(8)
        .map(|c| f64::from_le_bytes(c.try_into().unwrap()).to_bits())
        .collect();
    let (mz, int) = vals.split_at(vals.len() / 2);
    (head, mz.to_vec(), int.to_vec())
}

/// The entry of `p` for `--scan which`.
fn entry(p: &Path, which: &str) -> serde_json::Value {
    let o = cli(&["raw", "info", p.to_str().unwrap(), "--tic", "--scan", which]);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let d: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(d["schema"], "raw-tic/1");
    assert_eq!(d["provenance"]["files"][0]["sha256"], "");
    d["files"][0].clone()
}

/// The scan of the apex as the page asks it: the first highest point of the TIC, then the scan nearest to its time.
fn apex_k(index: &[readers::ScanEntry]) -> usize {
    let (rt, tic) = tic_ms1(index);
    let mut b = 0;
    (1..tic.len()).for_each(|i| {
        if tic[i] > tic[b] {
            b = i
        }
    });
    early_scan::nearest(index, rt[b]).unwrap()
}

#[test]
fn the_scan_is_the_one_the_reader_gives_without_an_index() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("s.raw");
    std::fs::write(&p, thermo::Raw::tsq(63, 40).bytes()).unwrap();
    let mut l = readers::open(set(&p), &Limits::desktop()).unwrap();
    let index = l.index(0).unwrap().to_vec();
    let id = l.samples()[0].id.to_string();
    let mut want = |k: usize| said_bytes(&early_scan::bytes(&mut *l, 0, k).unwrap());
    let e = entry(&p, "apex");
    assert_eq!(e["scan_source"], "scan_head");
    assert_eq!(said(&e["scan"]), want(apex_k(&index)));
    for k in [0, 17, 39] {
        assert_eq!(
            said(&entry(&p, &k.to_string())["scan"]),
            want(k),
            "scan {k}"
        );
    }
    let t = index[23].rt;
    let k = early_scan::nearest(&index, t).unwrap();
    assert_eq!(said(&entry(&p, &format!("@{t}"))["scan"]), want(k));
    // a sample asked by id goes the reader's way: the same scan
    let o = cli(&[
        "raw",
        "info",
        p.to_str().unwrap(),
        "--tic",
        "--scan",
        "17",
        "--sample",
        &id,
    ]);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let d: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(d["files"][0]["scan_source"], "reader");
    assert_eq!(said(&d["files"][0]["scan"]), want(17));
    // without --scan the entry has no scan; a scan the file does not have, a bad value and --scan without --tic are usage errors
    let o = cli(&["raw", "info", p.to_str().unwrap(), "--tic"]);
    let d: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert!(d["files"][0].get("scan").is_none());
    for bad in [
        &["--tic", "--scan", "40"][..],
        &["--tic", "--scan", "top"],
        &["--scan", "1"],
    ] {
        let mut args = vec!["raw", "info", p.to_str().unwrap()];
        args.extend_from_slice(bad);
        assert_eq!(cli(&args).status.code(), Some(2), "{bad:?}");
    }
}

#[test]
fn the_apex_of_every_raw_is_the_readers() {
    let Some(root) = dati_percorsi::radice() else {
        eprintln!("SKIP: no data repository");
        return;
    };
    let mut files: Vec<PathBuf> = std::fs::read_dir(root.join("dati/formati/thermo/raw"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("raw")))
        .collect();
    files.sort();
    let mut read = 0;
    for p in &files {
        let Ok(mut l) = readers::open(set(p), &Limits::desktop()) else {
            continue;
        };
        let Ok(index) = l.index(0).map(<[_]>::to_vec) else {
            continue;
        };
        if index.is_empty() {
            continue;
        }
        let e = entry(p, "apex");
        let want = said_bytes(&early_scan::bytes(&mut *l, 0, apex_k(&index)).unwrap());
        assert_eq!(said(&e["scan"]), want, "{}", p.display());
        read += 1;
    }
    assert!(read > 0);
}

#[test]
fn child_selector_preserves_both_physical_packets_and_reports_absence() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("pair.raw");
    let file = p.to_str().unwrap();
    let data = mzlab_rawsynth::set::files()
        .into_iter()
        .find(|f| f.name == "exploris_dda_v66.raw")
        .unwrap();
    std::fs::write(&p, data.bytes).unwrap();
    let mut warm = mzlab_core::rawreader::Warm::open(set(&p), &mut |_, _| {}).unwrap();
    let mut reader = readers::open(set(&p), &Limits::desktop()).unwrap();
    let index = reader.index(0).unwrap().to_vec();
    let time = format!("child:@{}", index[3].rt);
    for (selector, k) in [
        ("child:apex", apex_k(&index)),
        ("child:0", 0),
        (time.as_str(), 3),
    ] {
        let o = cli(&[
            "raw", "info", file, "--json", "--tic", "--scan", selector, "--sample", "1",
        ]);
        assert_eq!(
            o.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&o.stderr)
        );
        let d: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
        assert_eq!(d["schema"], "raw-tic/1");
        assert_eq!(d["provenance"]["params"]["scan"], selector);
        let e = &d["files"][0];
        assert_eq!(e["scan_source"], "scan_head");
        assert_eq!(
            said(&e["scan"]),
            said_bytes(&early_scan::bytes(&mut *reader, 0, k).unwrap())
        );
        assert_eq!(said(&e["child"]), said_bytes(&warm.child(k).unwrap()));
        assert_eq!(e["child"]["parent"], k);
    }
    assert!(entry(&p, "0").get("child").is_none());
    // An MS2 cannot parent the following MS2, even if they share the same survey.
    let o = cli(&["raw", "info", file, "--json", "--tic", "--scan", "child:1"]);
    assert_eq!(o.status.code(), Some(5));
    let err: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(err["schema"], "error/1");
    assert_eq!(err["report"]["schema"], "raw-tic/1");
    let e = &err["report"]["files"][0];
    assert_eq!(e["scan"]["k"], 1);
    assert_eq!(e.get("child"), Some(&serde_json::Value::Null));
    for invalid in ["child:", "child:@NaN", "child:6", "child:child:0"] {
        assert_eq!(
            cli(&["raw", "info", file, "--tic", "--scan", invalid])
                .status
                .code(),
            Some(2)
        );
    }
}
