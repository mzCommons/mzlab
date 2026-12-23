//! `mzlab-cli table spectra` on the synthetic identity series: the file is the one of the engine function the page and the app call, and what is missing is said.
//! The series tests are skipped without python3 and numpy (`MZLAB_GOLDEN_STRICT=1` fails instead).

use std::path::{Path, PathBuf};

use mzlab_core::budget::sha256_hex;
use mzlab_core::json::{parse, Value};
use mzlab_feat::store::Slice;
use mzlab_ops::run::table::core::ms2_file;

use crate::flow_link_tests::{fixture, hypotheses, series};
use crate::flow_tablematch_tests::{run as run_plan, NAMES};

fn run(args: &[&str]) -> (u8, String, String) {
    let all: Vec<String> = ["table", "spectra"]
        .iter()
        .chain(args)
        .map(|s| s.to_string())
        .collect();
    let o = crate::execute(&all);
    (o.code, String::from_utf8(o.stdout).unwrap(), o.stderr)
}

fn s(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

/// The aligned table of the series and a folder with its indexes under the names of the files.
fn made(tag: &str) -> Option<(PathBuf, PathBuf, PathBuf)> {
    let dir = fixture(&series(tag)?, "", &hypotheses());
    std::fs::write(dir.join("lib.mgf"), "BEGIN IONS\nEND IONS\n").unwrap();
    run_plan(&dir, "");
    let idx = dir.join("idx");
    std::fs::create_dir_all(&idx).unwrap();
    for n in NAMES {
        std::fs::copy(
            dir.join("work").join(format!("idx-{n}.mzidx")),
            idx.join(format!("{n}.mzidx")),
        )
        .unwrap();
    }
    Some((dir.join("work").join("gap.mzfeat"), idx, dir))
}

fn engine(table: &Path, idx: &Path, samples: &Path, spec: &str, kind: &str) -> String {
    let (t, samples) = (
        std::fs::read(table).unwrap(),
        std::fs::read_to_string(samples).unwrap(),
    );
    let open = |k: usize| crate::flow_base::open(&idx.join(format!("{}.mzidx", NAMES[k])));
    let mut at = Slice(&t);
    ms2_file(
        &mut at,
        t.len() as u64,
        &samples,
        spec,
        &sha256_hex(&t),
        1,
        kind,
        open,
    )
    .unwrap()
}

#[test]
fn the_file_is_the_one_of_the_engine_and_the_document_describes_it() {
    let Some((table, idx, dir)) = made("tspec") else {
        return;
    };
    let samples = dir.join("samples.json");
    let (t, i, sm) = (s(&table), s(&idx), s(&samples));
    let base = [t.as_str(), "--index", &i, "--samples", &sm];
    for (word, kind) in [("mgf", "mgf"), ("unit", "mgf_unit"), ("sirius", "sirius")] {
        let want = engine(&table, &idx, &samples, "", kind);
        let (code, out, err) = run(&[&base[..], &["--format", word]].concat());
        assert_eq!((code, out == want, err.as_str()), (0, true, ""), "{kind}");
    }
    let want = engine(
        &table,
        &idx,
        &samples,
        r#"{"ms2_spectrum":"consensus","ms2_background":true}"#,
        "mgf",
    );
    let set = [
        "--set",
        "ms2_spectrum=consensus",
        "--set",
        "ms2_background=true",
    ];
    assert_eq!(run(&[&base[..], &set].concat()).1, want);

    // the document: counted on the file, with the text only when nothing else holds it
    let want = engine(&table, &idx, &samples, "", "mgf");
    let (_, doc, _) = run(&[&base[..], &["--json"]].concat());
    let v = parse(doc.as_bytes()).unwrap();
    let n = |k: &str| v.get(k).and_then(Value::f64).unwrap() as usize;
    assert_eq!(n("spectra"), want.matches("BEGIN IONS").count());
    assert!(n("rows") >= n("spectra") && n("spectra") > 0 && n("bytes") == want.len());
    assert_eq!(v.get("text").and_then(Value::str), Some(want.as_str()));
    let out = dir.join("rows.mgf");
    let o = s(&out);
    let (code, dry, _) = run(&[&base[..], &["--dry-run", "--out", &o]].concat());
    assert!(code == 0 && !out.exists() && !dry.contains("\"text\""));
    let (code, told, _) = run(&[&base[..], &["--json", "--out", &o]].concat());
    assert_eq!((code, told), (0, dry));
    assert_eq!(std::fs::read_to_string(&out).unwrap(), want);
    assert!(run(&[&t, "--index", &i])
        .2
        .contains("note.table.row.samples"));

    // two indexes away: both raw files are named and nothing is written
    for k in [1, 3] {
        std::fs::remove_file(idx.join(format!("{}.mzidx", NAMES[k]))).unwrap();
    }
    std::fs::remove_file(&out).unwrap();
    let (code, err, _) = run(&[&base[..], &["--json", "--out", &o]].concat());
    assert_eq!(code, 4);
    assert!(
        err.contains("SIN_dark.mzML, SIN_t05min.mzML") && !out.exists(),
        "{err}"
    );
}

#[test]
fn a_table_without_ms2_has_its_own_code_and_wrong_options_are_usage() {
    let c = super::super::table_row_cmd::tests::case("spectra");
    let p = |f: &str| s(&c.dir.join(f));
    let (t, i, out) = (p("t.mzfeat"), p("idx"), p("x.ms"));
    let (code, text, err) = run(&[&t, "--index", &i, "--format", "sirius", "--out", &out]);
    assert_eq!((code, text.as_str()), (1, ""));
    assert!(err.contains("err.tablems2.none") && !Path::new(&out).exists());
    for bad in [
        vec![t.as_str()],
        vec![&t, "--index", &i, "--format", "msp"],
        vec![&t, "--index", &i, "--set", "ms2_spectrum=mean"],
        vec![&t, &t, "--index", &i],
        vec!["--index", &i],
    ] {
        assert_eq!(run(&bad).0, 2, "{bad:?}");
    }
    assert_eq!(run(&["/no/t.mzfeat", "--index", &i]).0, 4);
    let _ = std::fs::remove_dir_all(&c.dir);
}
