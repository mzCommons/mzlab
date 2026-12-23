//! A `.wiff.scan` whose blocks have a version no real file verified (4: a head of four ranges) is read with the nearest layout (the head of 1 to 3 with one more
//! range), through the engine (`Wiff::run`) and through the reader the site uses, which tells it in `method/1.warnings` (`meta.versionGuessed`). Synthetic pair `nuova`
//! of `tools/wiff_riferimento.py`; skipped without python3 (`MZLAB_GOLDEN_STRICT=1` fails instead).

#![cfg(feature = "sciex")]

use std::path::Path;
use std::process::Command;

use mzlab_core::readers::{self, FileSet, Limits, Member};
use mzlab_core::wiff::{container, Wiff};
use serde_json::Value;

#[test]
fn blocks_of_version_4_are_read_and_the_method_says_so() {
    let out = std::env::temp_dir().join(format!("mzlab_wiff_nuova_{}", std::process::id()));
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/wiff_riferimento.py");
    if !Command::new("python3")
        .arg(script)
        .arg(&out)
        .output()
        .is_ok_and(|o| o.status.success())
    {
        assert!(
            std::env::var("MZLAB_GOLDEN_STRICT").is_err(),
            "python3 not available"
        );
        eprintln!("SKIP wiff_newer_block_version: python3 not available");
        return;
    }
    let want: Value =
        serde_json::from_slice(&std::fs::read(out.join("riferimento.json")).unwrap()).unwrap();
    let want = want["nuova"]["spectra"].as_array().unwrap();
    let (wiff, scan) = (
        std::fs::read(out.join("nuova.wiff")).unwrap(),
        std::fs::read(out.join("nuova.wiff.scan")).unwrap(),
    );

    // the engine
    let ole = container(wiff.clone(), "nuova").unwrap();
    let mut bytes = scan.clone();
    let run = Wiff::open(&ole, "nuova", Some(bytes.len() as u64), 1)
        .unwrap()
        .run(&mut bytes)
        .unwrap();
    assert_eq!(run.spectra.len(), want.len());
    for (g, e) in run.spectra.iter().zip(want) {
        let mz = e["mz"].as_array().unwrap();
        assert_eq!(g.mz.len(), mz.len(), "{}", g.id);
        assert!(
            g.mz.iter()
                .zip(mz)
                .all(|(a, b)| (a - b.as_f64().unwrap()).abs() < 1e-9),
            "{}",
            g.id
        );
    }

    // the reader: the same scans, nothing lost, and the notice in the method
    let member = |name: &str, data: Vec<u8>| Member {
        name: name.into(),
        dim: data.len() as u64,
        data: Box::new(data),
        sha1: None,
    };
    let fs = FileSet {
        members: vec![member("nuova.wiff", wiff), member("nuova.wiff.scan", scan)],
    };
    let mut r = readers::open(fs, &Limits::sito()).unwrap();
    assert_eq!(r.index(0).unwrap().len(), want.len());
    assert_eq!(r.losses(0).unwrap().lost(), 0);
    let method = r.method(0).unwrap();
    assert!(
        method.contains("meta.versionGuessed") && method.contains("scan block version 4"),
        "{method}"
    );
    let doc = mzlab_core::json::parse(method.as_bytes()).unwrap();
    let v = readers::report::version_in(doc.get("warnings").unwrap().arr()).unwrap();
    assert_eq!(
        (v.format, v.mark, v.found, v.read_as),
        ("sciex-wiff", "scan block version", "4", "3")
    );
    let _ = std::fs::remove_dir_all(&out);
}
