//! `mzlab-cli table parent-msn` through `execute`: the spectra the block `interp` of a `.mzfeat` holds, a table without them, and one exit code per failure.

use std::path::{Path, PathBuf};

use mzlab_feat::interp::store::append;

/// Two invented spectra of the parent (m/z and formulas are made up).
const MSN: &str = r#"[{"id":"305@cid30","level":2,"activation":"cid","collision_energy":30,"precursor_mz":305.1,"formula":"C9H9N2O3","scans":2,"peaks":[[244.06,47.5],[261.08,100]],"formulas":[null,"C8H9N2O2"]},{"id":"305@cid30>261@cid35","level":3,"activation":"cid","collision_energy":35,"precursor_mz":261.08,"formula":null,"scans":1,"peaks":[[217.12,100]],"formulas":[null]}]"#;

fn table(name: &str, msn: Option<&str>) -> PathBuf {
    let src =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../mzlab-feat/tests/data/polpair/pos.mzfeat");
    let mut bytes: Vec<u8> = std::fs::read(src).unwrap();
    let size = bytes.len() as u64;
    let meta = match msn {
        Some(m) => format!("{{\"parent\":{{\"infusions\":2,\"msn\":{m}}}}}"),
        None => {
            return {
                let p =
                    std::env::temp_dir().join(format!("pmsn_{}_{name}.mzfeat", std::process::id()));
                std::fs::write(&p, &bytes).unwrap();
                p
            }
        }
    };
    let mut out: Vec<u8> = Vec::new();
    append(&mut bytes, size, &mut out, &meta, &[]).unwrap();
    let p = std::env::temp_dir().join(format!("pmsn_{}_{name}.mzfeat", std::process::id()));
    std::fs::write(&p, out).unwrap();
    p
}

fn go(extra: &[&str]) -> crate::Outcome {
    let mut a: Vec<String> = vec!["table".into(), "parent-msn".into()];
    a.extend(extra.iter().map(|s| s.to_string()));
    crate::execute(&a)
}

#[test]
fn the_spectra_of_the_block_are_printed_as_the_page_reads_them() {
    let t = table("all", Some(MSN));
    let o = go(&[t.to_str().unwrap(), "--json"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let want = format!("{{\"schema\":\"parentmsn/1\",\"infusions\":2,\"spectra\":{MSN}}}\n");
    assert_eq!(String::from_utf8(o.stdout).unwrap(), want);
    assert_eq!(o.stderr, "2 spectra\n");
}

#[test]
fn a_level_keeps_the_spectra_of_that_level() {
    let t = table("level", Some(MSN));
    let o = go(&[t.to_str().unwrap(), "--level", "3"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let text = String::from_utf8(o.stdout).unwrap();
    assert!(
        text.contains("305@cid30>261@cid35") && !text.contains("\"id\":\"305@cid30\""),
        "{text}"
    );
    assert_eq!(o.stderr, "1 spectra\n");
}

#[test]
fn a_table_without_an_infusion_gives_no_spectrum_and_exit_0() {
    let t = table("none", None);
    let o = go(&[t.to_str().unwrap()]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert_eq!(
        String::from_utf8(o.stdout).unwrap(),
        "{\"schema\":\"parentmsn/1\",\"infusions\":0,\"spectra\":[]}\n"
    );
}

#[test]
fn usage_a_missing_table_and_an_input_as_output_have_their_codes() {
    let t = table("codes", Some(MSN));
    let p = t.to_str().unwrap();
    assert_eq!(go(&[]).code, 2);
    assert_eq!(go(&[p, "--level", "1"]).code, 2);
    assert_eq!(go(&[p, "--level", "x"]).code, 2);
    assert_eq!(go(&[p, "--out", p]).code, 2);
    assert_eq!(go(&["/nonexistent/x.mzfeat"]).code, 4);
    assert_eq!(go(&[p, "--out", "/nonexistent/dir/out.json"]).code, 6);
}
