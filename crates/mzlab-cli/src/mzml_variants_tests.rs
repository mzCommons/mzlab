//! The mzML variants of `tools/mzml_variants.py` (the conformance matrix, docs/agenti/mzml-matrix.md) through `canali`, `features` and `validate`: each opens
//! or fails with the key the matrix states. Skipped without `python3` + numpy (the generator is a tool, not a runtime dependency).
use std::path::{Path, PathBuf};
use std::process::Command;

fn generate(dir: &Path) -> bool {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/mzml_variants.py");
    Command::new("python3")
        .arg("-I")
        .arg(script)
        .arg(dir)
        .status()
        .is_ok_and(|s| s.success())
}

fn cli(args: &[&str]) -> crate::Outcome {
    crate::execute(&args.iter().map(|x| x.to_string()).collect::<Vec<_>>())
}

/// Variants that open: `canali` lists the channels and `features` builds the table.
const OPEN: [&str; 16] = [
    "ms3_4.mzML",
    "plain_64_z.mzML",
    "plain_32_raw.mzML",
    "plain_32_z.mzML",
    "indexed.mzML",
    "bigoffsets.mzML",
    "crlf.mzML",
    "bom.mzML",
    "ms3_4.mzML",
    "ms3_only_idx.mzML",
    "profile.mzML",
    "mobility.mzML",
    "rpg.mzML",
    "scansettings.mzML",
    "chroms_all.mzML",
    "gz.mzML.gz",
];

/// Variants that fail cleanly, with the key of the error.
const REFUSED: [(&str, &str); 2] = [
    ("empty.mzML", "err.file.empty"),
    ("notxml.mzML", "err.file.notMzml"),
];

/// Variants with damaged spectra or traces: they open with all the rest and the CLI counts the damage on stderr (`warn.file.damaged`).
const DAMAGED: [&str; 8] = [
    "badb64.mzML",
    "damaged_nan.mzML",
    "damaged_lengths.mzML",
    "damaged_b64.mzML",
    "damaged_zlib.mzML",
    "damaged_trace.mzML",
    "damaged_xml.mzML",
    "damaged_xml_trace.mzML",
];

/// Opens with the spectra it has; its scan table says how many its list declares (`table_of_truncated_file_declares_more_than_it_holds`).
const PARTIAL: [&str; 1] = ["truncated.mzML"];

#[test]
fn every_variant_opens_or_fails_with_its_key() {
    let dir = std::env::temp_dir().join(format!("mzlab_cli_var_{}", std::process::id()));
    if !generate(&dir) {
        eprintln!("skipped: python3 with numpy not available");
        return;
    }
    let p = |n: &str| -> PathBuf { dir.join(n) };
    for n in OPEN {
        let o = cli(&["file", "channels", p(n).to_str().unwrap()]);
        assert_eq!(o.code, 0, "{n}: {}", o.stderr);
        let tmp = dir.join(format!("t_{n}"));
        std::fs::create_dir_all(&tmp).unwrap();
        let csv = crate::features(&[p(n)], "{}", &tmp).unwrap_or_else(|e| panic!("{n}: {e:?}"));
        assert!(csv.starts_with("id,mz,rt"), "{n}: {csv}");
    }
    for (n, key) in REFUSED {
        let o = cli(&["file", "channels", p(n).to_str().unwrap()]);
        assert_ne!(o.code, 0, "{n}");
        assert!(o.stderr.contains(key), "{n}: {}", o.stderr);
    }
    // a file read in part opens, with the exit code that says so
    let o = cli(&["file", "channels", p("truncated.mzML").to_str().unwrap()]);
    assert_eq!(o.code, 3, "{}", o.stderr);
    for n in DAMAGED {
        let o = cli(&["file", "channels", p(n).to_str().unwrap()]);
        assert_eq!(o.code, 3, "{n}: {}", o.stderr);
        // the index build says what it lost (the CLI writes it on stderr): one damaged spectrum or trace, the others read
        let idx = dir.join(format!("{n}.mzidx"));
        let l = crate::flow_pace::build_index_with(
            &p(n),
            "",
            &idx,
            mzlab_core::budget_auto::native_index_budget(),
            &mut |_, _| {},
            &None,
        )
        .unwrap();
        assert_eq!(l.cause, "warn.file.damaged", "{n}");
        assert_eq!(l.damaged() + l.traces, 1, "{n}");
    }
    assert_eq!(
        PARTIAL.len() + OPEN.len() + REFUSED.len() + DAMAGED.len(),
        27
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// `validate` agrees with the matrix on the structure of the files that open.
#[test]
fn validate_flags_the_truncated_file_and_the_garbage() {
    let dir = std::env::temp_dir().join(format!("mzlab_cli_val_{}", std::process::id()));
    if !generate(&dir) {
        return;
    }
    for n in ["truncated.mzML", "empty.mzML", "notxml.mzML", "badb64.mzML"] {
        let o = cli(&["file", "validate", dir.join(n).to_str().unwrap()]);
        let all = format!("{}{}", String::from_utf8_lossy(&o.stdout), o.stderr);
        assert!(all.contains("INVALID"), "{n}: {all}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The warning of the page and of the CLI rests on this: the declared count of the list against the rows read.
#[test]
fn the_table_of_a_truncated_file_declares_more_than_it_holds() {
    let dir = std::env::temp_dir().join(format!("mzlab_cli_trunc_{}", std::process::id()));
    if !generate(&dir) {
        eprintln!("skipped: python3 with numpy not available");
        return;
    }
    let count = |n: &str| {
        let f = dir.join(n);
        let size = std::fs::metadata(&f).unwrap().len();
        let t = mzlab_core::scantable::read(&mut std::fs::File::open(&f).unwrap(), size).unwrap();
        (t.rows.len(), t.declared)
    };
    let (read, declared) = count("truncated.mzML");
    assert!(declared > read && read > 0, "{read} of {declared}");
    let (read, declared) = count("plain_64_z.mzML");
    assert_eq!(read, declared);
    let _ = std::fs::remove_dir_all(&dir);
}

/// An empty trace is declared by the file, so the count is the same for the plain file and for its `.gz` (read through the index).
#[test]
fn a_gzip_file_counts_the_empty_chromatograms_like_the_plain_file() {
    let dir = std::env::temp_dir().join(format!("mzlab_cli_gzchrom_{}", std::process::id()));
    if !generate(&dir) {
        eprintln!("skipped: python3 with numpy not available");
        return;
    }
    let text = std::fs::read_to_string(dir.join("ms3_4.mzML")).unwrap();
    let empty = r#"<chromatogram index="9" id="TIC" defaultArrayLength="0"><cvParam cvRef="MS" accession="MS:1000235" name="total ion current chromatogram"/></chromatogram>"#;
    assert!(text.contains("</run>") && !text.contains("<chromatogramList"));
    let plain = dir.join("empty_trace.mzML");
    std::fs::write(&plain, text.replace("</run>", &format!(r#"<chromatogramList count="1" defaultDataProcessingRef="dp">{empty}</chromatogramList></run>"#))).unwrap();
    let gz = dir.join("empty_trace.mzML.gz");
    let zipped = Command::new("python3")
        .arg("-I")
        .arg("-c")
        .arg("import gzip,shutil,sys; shutil.copyfileobj(open(sys.argv[1],'rb'), gzip.open(sys.argv[2],'wb'))")
        .arg(&plain)
        .arg(&gz)
        .status()
        .is_ok_and(|s| s.success());
    assert!(zipped);
    let count = |f: &Path| {
        let o = cli(&["file", "info", f.to_str().unwrap(), "--json"]);
        assert_eq!(o.code, 0, "{}", o.stderr);
        let doc: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
        doc.pointer("/files/0/samples/0/items/items/0/info/chromatograms")
            .and_then(|v| v.as_i64())
            .unwrap()
    };
    let (a, b) = (count(&plain), count(&gz));
    assert_eq!(a, b);
    assert!(a >= 1);
    let _ = std::fs::remove_dir_all(&dir);
}
