//! A Thermo version no real file verified, through the CLI: `file info` and `file convert --json` name the format, the mark, the number found and the one it
//! was read as; a known version names none. Synthetic file, invented numbers.

#[path = "../../mzlab-lettori/tests/common/thermo.rs"]
#[allow(dead_code)]
mod thermo;

use mzlab_core::json::{parse, Value};
use std::path::Path;
use std::process::Command;

fn run(args: &[&str]) -> Value {
    let o = Command::new(env!("CARGO_BIN_EXE_mzlab-cli"))
        .args(args)
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(o.status.success(), "{args:?}: {err}");
    parse(&o.stdout).unwrap()
}

/// `read_report.version` as `file info` and as `file convert` give it.
fn versions(dir: &Path, declared: u32) -> [Value; 2] {
    let mut raw = thermo::Raw::tsq(57, 60);
    raw.declared_version = declared;
    let file = dir.join(format!("v{declared}.raw"));
    std::fs::write(&file, raw.bytes()).unwrap();
    let file = file.to_str().unwrap();
    let info = run(&["file", "info", file]);
    let sample = info.get("files").unwrap().arr()[0].get("samples").unwrap();
    let out = dir.join(format!("out{declared}"));
    let made = run(&[
        "file",
        "convert",
        file,
        "--out",
        out.to_str().unwrap(),
        "--json",
    ]);
    let of = |v: &Value| {
        v.get("read_report")
            .unwrap()
            .get("version")
            .unwrap()
            .clone()
    };
    [
        of(&sample.arr()[0]),
        of(&made.get("items").unwrap().arr()[0]),
    ]
}

#[test]
fn an_unverified_version_is_named_by_info_and_convert_and_a_known_one_is_not() {
    let dir = std::env::temp_dir().join(format!("mzlab-version-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for v in versions(&dir, 57) {
        assert_eq!(v, Value::Null);
    }
    for v in versions(&dir, 58) {
        let t = |k: &str| v.get(k).and_then(|x| x.str()).unwrap_or_default();
        let named = [t("format"), t("mark"), t("found"), t("read_as")];
        assert_eq!(named, ["thermo-raw", "version", "58", "57"]);
        assert_eq!(v.get("verified").and_then(|x| x.bool()), Some(false));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// How the file is built goes to `--json` (the params of a refused file, the read report of an opened one) with every text blanked, never to the line a person reads.
#[test]
fn the_header_is_in_the_json_and_not_in_the_line() {
    let dir = tempfile::tempdir().unwrap();
    let write = |layout, declared: u32| {
        let mut raw = thermo::Raw::tsq(layout, 60);
        raw.declared_version = declared;
        let file = dir.path().join(format!("v{declared}.raw"));
        std::fs::write(&file, raw.bytes()).unwrap();
        file.to_str().unwrap().to_string()
    };
    let o = Command::new(env!("CARGO_BIN_EXE_mzlab-cli"))
        .args(["file", "info", &write(63, 65), "--json"])
        .output()
        .unwrap();
    let (said, doc) = (String::from_utf8_lossy(&o.stderr), parse(&o.stdout));
    let head = |v: &Value| v.get("head").and_then(|h| h.str()).map(str::to_string);
    let refused = head(doc.unwrap().get("params").unwrap()).unwrap();
    assert!(refused.starts_with("0000 --") && refused.contains("\n0020 "));
    assert!(
        said.contains("Version 65") && !said.contains("0020 "),
        "{said}"
    );

    for v in versions(dir.path(), 58) {
        assert!(head(&v).unwrap().starts_with("0000 --"), "{v:?}");
    }
}
