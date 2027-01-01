//! A file cut short: every command that reads it says `warn.file.truncated`, on the first read and again on a cached index, whatever thread
//! built the index. Real processes, synthetic files.

#[path = "shared/cli_at.rs"]
mod cli_at;

use std::path::{Path, PathBuf};
use std::process::Command;

use cli_at::cli;

/// An mzXML of 200 centroid scans cut after 60 % of its bytes (a file another reader than the mzML one takes).
fn cut_mzxml() -> String {
    const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::from(
        "<?xml version=\"1.0\"?>\n<mzXML xmlns=\"http://sashimi.sourceforge.net/schema_revision/mzXML_3.2\">\n<msRun scanCount=\"200\">\n",
    );
    for i in 1..=200u32 {
        let mut b = Vec::new();
        for k in 0..12u32 {
            b.extend((100.0 + 3.0 * k as f32).to_be_bytes());
            b.extend((50.0 + ((i * k) % 97) as f32).to_be_bytes());
        }
        let text: String = b
            .chunks(3)
            .flat_map(|c| {
                let n = c.iter().fold(0u32, |a, &x| a << 8 | u32::from(x)) << (8 * (3 - c.len()));
                (0..4).map(move |j| {
                    if j > c.len() {
                        '='
                    } else {
                        B64[(n >> (18 - 6 * j) & 63) as usize] as char
                    }
                })
            })
            .collect();
        s += &format!(
            "<scan num=\"{i}\" msLevel=\"1\" peaksCount=\"12\" retentionTime=\"PT{}S\" centroided=\"1\" polarity=\"+\"><peaks precision=\"32\" byteOrder=\"network\" contentType=\"m/z-int\">{text}</peaks></scan>\n",
            i
        );
    }
    s.truncate(s.len() * 6 / 10);
    s
}

/// A folder with `a.mzXML` and `b.mzXML` (the cut file twice) and `c.mzML`, a synthetic mzML cut the same way.
fn fixture(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mzlab-cli-{}-cut-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for name in ["a.mzXML", "b.mzXML"] {
        std::fs::write(dir.join(name), cut_mzxml()).unwrap();
    }
    let tools = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools");
    let script = "import sys, numpy as np; sys.path.insert(0, sys.argv[1]); from pathlib import Path; \
                  import dati_sintetici as d; p = Path(sys.argv[2]); d.full_scan(p, 60, np.random.default_rng(1)); \
                  b = p.read_bytes(); p.write_bytes(b[:len(b) * 6 // 10])";
    let made = Command::new("python3")
        .args(["-c", script])
        .arg(&tools)
        .arg(dir.join("c.mzML"))
        .output()
        .expect("python3 with numpy makes the synthetic mzML");
    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
    dir
}

/// Runs `args` twice on one cache: the index is built, then served, and both calls say each file of `cut` once, with the exit code `code`.
fn says_twice(dir: &Path, args: &[&str], cut: &[&str], code: i32) {
    let cache = format!("cache-{}", args.join("-").replace(['.', ' '], "_"));
    let mut call = args.to_vec();
    call.extend(["--cache", &cache]);
    for (run, how) in ["index built", "index reused"].into_iter().enumerate() {
        let o = cli(&call, dir);
        let err = String::from_utf8_lossy(&o.stderr);
        assert_eq!(o.status.code(), Some(code), "{args:?} run {run}: {err}");
        assert!(err.contains(how), "{args:?} run {run}: {err}");
        for name in cut {
            let line = format!("warn.file.truncated: {name}:");
            assert_eq!(
                err.matches(&line).count(),
                1,
                "{args:?} run {run}, {name}: {err}"
            );
        }
    }
}

#[test]
fn a_cut_file_of_a_reader_is_said_by_every_command_twice() {
    let dir = fixture("reader");
    says_twice(&dir, &["features", "a.mzXML"], &["a.mzXML"], 0);
    // two files: their indexes are built on the threads of a pool
    says_twice(
        &dir,
        &["features", "a.mzXML", "b.mzXML"],
        &["a.mzXML", "b.mzXML"],
        0,
    );
    says_twice(
        &dir,
        &["estimate", "a.mzXML", "b.mzXML"],
        &["a.mzXML", "b.mzXML"],
        0,
    );
    says_twice(&dir, &["file", "info", "a.mzXML"], &["a.mzXML"], 3);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_cut_mzml_is_said_again_when_its_index_is_reused() {
    let dir = fixture("mzml");
    says_twice(&dir, &["features", "c.mzML"], &["c.mzML"], 0);
    says_twice(&dir, &["estimate", "c.mzML"], &["c.mzML"], 0);
    says_twice(&dir, &["file", "info", "c.mzML"], &["c.mzML"], 3);
    let _ = std::fs::remove_dir_all(&dir);
}
