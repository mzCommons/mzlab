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

/// A folder with `a.mzXML` and `b.mzXML` (the cut file twice), `c.mzML`, a synthetic mzML cut the same way, and `p.mzML`, a cut one with profile scans.
fn fixture(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mzlab-cli-{}-cut-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for name in ["a.mzXML", "b.mzXML"] {
        std::fs::write(dir.join(name), cut_mzxml()).unwrap();
    }
    let tools = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools");
    let script = "import sys, numpy as np; sys.path.insert(0, sys.argv[1]); from pathlib import Path; \
                  import dati_sintetici as d; p = Path(sys.argv[2]); q = p.with_name('p.mzML'); \
                  d.full_scan(p, 60, np.random.default_rng(1)); d.full_scan_profile(q, 15, np.random.default_rng(1)); \
                  [f.write_bytes(f.read_bytes()[:f.stat().st_size * 6 // 10]) for f in (p, q)]";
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

/// The centroiding step writes a whole file from a cut one, so the loss is its to say: on stderr and in the record of the run, also when the run
/// is done again in the same folder and every step is reused.
#[test]
fn a_flow_that_centroids_a_cut_mzml_says_it_and_records_it() {
    let dir = fixture("flow");
    let plan = r#"{"format":"mzflow/2","inputs":[{"name":"p.mzML"}],"steps":[
        {"id":"cen","step":"spectra.centroid@1","in":{"source":"file:p.mzML"}},
        {"id":"idx","step":"index.mzidx@1","in":{"source":"cen.mzml"}}]}"#;
    std::fs::write(dir.join("plan.json"), plan).unwrap();
    for (run, reused) in [false, true].into_iter().enumerate() {
        let o = cli(&["flow", "run", "plan.json", "--out", "r", "--json"], &dir);
        let err = String::from_utf8_lossy(&o.stderr);
        assert_eq!(o.status.code(), Some(0), "run {run}: {err}");
        assert_eq!(err.contains("reused"), reused, "run {run}: {err}");
        assert_eq!(
            err.matches("warn.file.truncated: p.mzML:").count(),
            1,
            "run {run}: {err}"
        );
        let report = std::fs::read_to_string(dir.join("r/report.json")).unwrap();
        for text in [&String::from_utf8_lossy(&o.stdout).into_owned(), &report] {
            assert!(text.contains("warn.file.truncated"), "run {run}: {text}");
        }
        assert!(report.contains("\"lost\""), "run {run}: {report}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// `flow batch` reads every file before its steps run: a step that centroids a cut mzML, or indexes a cut file of centroids handed on, does not say
/// the line again, on the first run and on the next, and each of two files of one name is named as its column.
#[test]
fn a_flow_batch_says_each_cut_file_once_by_the_name_of_its_column() {
    let dir = fixture("batch");
    std::fs::create_dir_all(dir.join("d2")).unwrap();
    // `p` has profile scans, `c` is of centroids
    for (file, twin) in [("p.mzML", "p (d2).mzML"), ("c.mzML", "c (d2).mzML")] {
        std::fs::copy(dir.join(file), dir.join("d2").join(file)).unwrap();
        let other = format!("d2/{file}");
        let out = format!("of {file}");
        for run in 0..2 {
            let o = cli(&["flow", "batch", file, &other, "--out", &out], &dir);
            let err = String::from_utf8_lossy(&o.stderr);
            assert_eq!(o.status.code(), Some(0), "{file} run {run}: {err}");
            for name in [file, twin] {
                let line = format!("warn.file.truncated: {name}:");
                assert_eq!(err.matches(&line).count(), 1, "{file} run {run}: {err}");
            }
            assert_eq!(err.matches("warn.file.truncated").count(), 2, "{err}");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Of two files of one name, the cut one is named as its column of the table, whichever comes first, also on a cached index.
#[test]
fn a_cut_twin_is_named_as_its_column() {
    let dir = fixture("twin");
    for d in ["d1", "d2"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    std::fs::copy(dir.join("c.mzML"), dir.join("d1/c.mzML")).unwrap();
    // `d2` holds the whole file
    let whole = "import sys, numpy as np; sys.path.insert(0, sys.argv[1]); from pathlib import Path; import dati_sintetici as d; \
                 d.full_scan(Path(sys.argv[2]), 60, np.random.default_rng(1))";
    let tools = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools");
    let made = Command::new("python3")
        .args(["-c", whole])
        .arg(&tools)
        .arg(dir.join("d2/c.mzML"))
        .status()
        .expect("python3 with numpy");
    assert!(made.success());
    for (files, said) in [
        (["d2/c.mzML", "d1/c.mzML"], "c (d1).mzML"),
        (["d1/c.mzML", "d2/c.mzML"], "c.mzML"),
    ] {
        for how in ["index built", "index reused"] {
            let mut call = vec!["features"];
            call.extend(files);
            let cache = format!("cache of {said}");
            call.extend(["--cache", &cache]);
            let o = cli(&call, &dir);
            let err = String::from_utf8_lossy(&o.stderr);
            assert!(err.contains(how), "{files:?}: {err}");
            let line = format!("warn.file.truncated: {said}:");
            assert_eq!(err.matches(&line).count(), 1, "{files:?}: {err}");
            assert_eq!(err.matches("warn.file.truncated").count(), 1, "{err}");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// An index the app kept says what its file lost (`source.lost`): `--cache` on the app's folder says it, the first call and the next.
#[test]
fn a_cut_mzml_is_said_through_the_index_the_app_kept() {
    let dir = fixture("app");
    let made = cli(&["file", "info", "c.mzML", "--cache", "made"], &dir);
    assert_eq!(made.status.code(), Some(3), "{made:?}");
    let index = std::fs::read_dir(dir.join("made"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.extension().is_some_and(|x| x == "mzidx"))
        .unwrap();
    // the folder as the app leaves it: the index under the name of the file, and the note of the engine that built it
    for (folder, args, code) in [
        ("info", &["file", "info", "c.mzML"][..], 3),
        ("features", &["features", "c.mzML"][..], 0),
    ] {
        let app = dir.join(folder);
        std::fs::create_dir_all(&app).unwrap();
        std::fs::copy(&index, app.join("c.mzML.mzidx")).unwrap();
        let stamp = format!(
            "f{}-e{}-b\t0\t0\t\t\n",
            mzlab_core::idx_newer::VERSION_MAX,
            env!("CARGO_PKG_VERSION")
        );
        std::fs::write(app.join("c.mzML.keep"), stamp).unwrap();
        for (run, how) in ["(kept by the app)", "index reused"]
            .into_iter()
            .enumerate()
        {
            let mut call = args.to_vec();
            call.extend(["--cache", folder]);
            let o = cli(&call, &dir);
            let err = String::from_utf8_lossy(&o.stderr);
            assert_eq!(o.status.code(), Some(code), "{folder} run {run}: {err}");
            assert!(err.contains(how), "{folder} run {run}: {err}");
            assert_eq!(
                err.matches("warn.file.truncated: c.mzML:").count(),
                1,
                "{folder} run {run}: {err}"
            );
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}
