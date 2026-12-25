//! `lr::file_entry` and `lr::open_items` answer like `App.files()` and `Session(...).info()` (`tools/session_reference.py`) on the synthetic
//! files and the examples, with the name guessed and with the sample table edited. Skipped without python3 and numpy
//! (`MZLAB_GOLDEN_STRICT=1` fails instead).

#![allow(clippy::disallowed_methods)] // tests compare against the standard sorts

use std::path::{Path, PathBuf};
use std::process::Command;

use mzlab_core::idxread::Index;
use mzlab_core::lr::{file_entry, open_items, Sample};
use mzlab_core::mzmlhead::Mzml;
use serde_json::Value;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn close(a: f64, b: f64) -> bool {
    a == b || (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0)
}
fn same(path: &str, got: &Value, want: &Value) {
    match (got, want) {
        (Value::Number(a), Value::Number(b)) => assert!(
            close(a.as_f64().unwrap(), b.as_f64().unwrap()),
            "{path}: {a} against {b}"
        ),
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len(), "{path}: length");
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                same(&format!("{path}[{i}]"), x, y);
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            assert_eq!(
                a.keys().collect::<Vec<_>>(),
                b.keys().collect::<Vec<_>>(),
                "{path}: keys"
            );
            for (k, y) in b {
                same(&format!("{path}.{k}"), &a[k], y);
            }
        }
        (a, b) => assert_eq!(a, b, "{path}"),
    }
}

/// Documented exception to the parity: the recognition of an infusion (`infusion.rs`) is Rust only. `explore.py` keeps the rule of
/// the constant RT and has neither `msn` nor the hint "infusion": the new fields are checked against themselves, then the values of
/// Python are put back.
fn infusion_exception(got: &mut Value, want: &Value) {
    let Some(o) = got.as_object_mut() else {
        return;
    };
    // `hr` (the loading table groups high-resolution files apart) exists only in the Rust engine
    o.remove("hr");
    // `scan_names` (the maker's name of the experiment, `scanname.rs`) exists only in the Rust engine: no new Python in `mzlab/`; its own tests
    // are `scanname/tests.rs` and `mzlab-cli/tests/maker_names_cli.rs`
    o.remove("scan_names");
    o.remove("mode");
    if let Some(m) = o.remove("msn")
        && let Some(inf) = o.get("infusion").and_then(Value::as_bool)
    {
        assert_eq!(inf, !m.is_null(), "infusion and msn disagree");
        if m["reason"] != "constant_rt" {
            o.insert("infusion".into(), want["infusion"].clone());
        }
    }
    // an MSn infusion is one item of kind `infusion` (not split into MS1 and MS2 parts, not `ms2`)
    if o.get("kind").and_then(Value::as_str) == Some("infusion") {
        o.insert("kind".into(), want["kind"].clone());
        if want.get("mixed").is_some() {
            o.insert("mixed".into(), want["mixed"].clone());
        }
    }
    if o.get("hint").and_then(Value::as_str) == Some("infusion") {
        o.insert("hint".into(), want["hint"].clone());
    }
}

/// The page judges a file not split in parts by the `hr` of its entry (`lr-sessione.js` `mixesResolutions`): it is the `hr` of its one item.
fn plain_entry_hr(
    stem: &str,
    k: &str,
    parts: usize,
    entry_hr: bool,
    got: &[mzlab_core::lr::OpenItem],
) {
    if parts > 1 {
        return;
    }
    assert_eq!(got.len(), 1, "{stem} {k}: a plain file is one item");
    assert_eq!(got.iter().any(|it| it.hr), entry_hr, "{stem} {k}: entry hr");
}

/// The sample table edited by the student: label, type, time, concentration and replicate.
fn edited_sample() -> Sample {
    Sample {
        label: Some("my sample".into()),
        typ: Some("standard".into()),
        time: Some(12.5),
        conc: Some(3.0),
        cunit: Some("ppm".into()),
        rep: Some("A".into()),
        sha256: None,
    }
}

#[test]
fn session_like_python() {
    let out = std::env::temp_dir().join(format!("mzlab-lr-{}", std::process::id()));
    let mut cmd = Command::new("python3");
    cmd.current_dir(root())
        .arg("tools/session_reference.py")
        .arg(&out);
    if let Ok(rd) = std::fs::read_dir(root().join("mzlab/web/esempi")) {
        let mut v: Vec<_> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "mzML"))
            .collect();
        v.sort();
        cmd.args(v);
    }
    let listing = match cmd.output() {
        Ok(o) if o.status.success() => String::from_utf8(o.stdout).unwrap(),
        other => {
            if std::env::var("MZLAB_GOLDEN_STRICT").is_ok() {
                panic!("the reference did not run: {other:?}");
            }
            eprintln!("python3/numpy not available: test skipped");
            return;
        }
    };
    let (mut files, mut items) = (0, 0);
    for line in listing.lines().filter(|l| !l.is_empty()) {
        let stem = PathBuf::from(line)
            .file_stem()
            .unwrap()
            .to_string_lossy()
            .to_string();
        let name = PathBuf::from(line)
            .file_name()
            .unwrap()
            .to_string_lossy()
            .to_string();
        let size = std::fs::metadata(line).unwrap().len();
        let idx_path = out.join(format!("{stem}.mzidx"));
        let isize = std::fs::metadata(&idx_path).unwrap().len();
        let mut idx = Index::open(std::fs::File::open(&idx_path).unwrap(), isize).unwrap();
        let mut m = Mzml::new(std::fs::File::open(line).unwrap(), size);
        let want: Value =
            serde_json::from_slice(&std::fs::read(out.join(format!("{stem}.lr.json"))).unwrap())
                .unwrap();
        let got =
            file_entry(&mut idx, &mut m, &name, size).unwrap_or_else(|e| panic!("{stem}: {e}"));
        let mut got: Value = serde_json::from_str(&got).unwrap();
        let (entry_hr, entry_parts) = (
            got["hr"].as_bool().unwrap(),
            got["mixed"].as_array().map_or(0, Vec::len),
        );
        let infusion = got["kind"] == "infusion"; // one item, where Python splits MS1 and MS2
        infusion_exception(&mut got, &want["entry"]);
        same(&format!("{stem} entry"), &got, &want["entry"]);
        for (k, s) in [("plain", Sample::default()), ("edited", edited_sample())] {
            let got = open_items(&mut idx, &mut m, &name, &s)
                .unwrap_or_else(|e| panic!("{stem} {k}: {e}"));
            plain_entry_hr(&stem, k, entry_parts, entry_hr, &got);
            let w = want[k].as_array().unwrap();
            if infusion {
                assert_eq!(got.len(), 1, "{stem} {k}: infusion items");
                continue;
            }
            assert_eq!(got.len(), w.len(), "{stem} {k}: items");
            for (i, (g, w)) in got.iter().zip(w).enumerate() {
                let mut g: Value = serde_json::from_str(&g.info).unwrap();
                infusion_exception(&mut g, w);
                same(&format!("{stem} {k}[{i}]"), &g, w);
                items += 1;
            }
        }
        files += 1;
    }
    assert!(files >= 8 && items >= 16, "{files} files, {items} items");
    let _ = std::fs::remove_dir_all(&out);
}
