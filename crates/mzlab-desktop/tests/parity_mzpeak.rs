//! The mzPeak archive the app writes (`mzpeak`) is the one of `mzlab-cli file mzpeak`: for an mzML the user opened and for the mzML of a maker's file (`nat2mzml`).
//! The same for an mzML written again (`file mzml`). The site is compared with the CLI in `tests/test_mzpeak_write_wasm.py`.
use std::path::{Path, PathBuf};

use mzlab_desktop::rpc::Answer;
use mzlab_desktop::State;
use serde_json::{json, Value};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn ask(st: &State, op: &str, p: &Value) -> Value {
    match st.rpc(op, p, &[]).unwrap() {
        Answer::Text(t) => serde_json::from_str(&t).unwrap(),
        Answer::Bytes(_) => panic!("bytes"),
    }
}

/// The only archive `mzlab-cli file mzpeak SRC` writes in `out`.
fn cli(src: &Path, out: &Path) -> Vec<u8> {
    cli_as("mzpeak", src, out)
}

/// The only file `mzlab-cli file WORD SRC` writes in `out`.
fn cli_as(word: &str, src: &Path, out: &Path) -> Vec<u8> {
    let words = [
        "file",
        word,
        src.to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
    ];
    let o = mzlab_cli::execute(&words.map(String::from));
    assert_eq!(o.code, 0, "{}", o.stderr);
    let made: Vec<_> = std::fs::read_dir(out)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert_eq!(made.len(), 1, "{made:?}");
    std::fs::read(&made[0]).unwrap()
}

/// The archive of the request `p`, saved as the page saves it.
fn app(st: &State, p: &Value, to: &Path) -> Vec<u8> {
    let a = ask(st, "mzpeak", p);
    st.save_copy(a["id"].as_u64().unwrap() as u32, to).unwrap();
    let b = std::fs::read(to).unwrap();
    assert_eq!(a["size"].as_u64(), Some(b.len() as u64));
    b
}

#[test]
fn the_archive_of_the_app_is_the_one_of_the_cli() {
    let dir = tempfile::tempdir().unwrap();
    let st = State::new();
    st.set_data_folder(dir.path().join("app"));
    st.set_index_folder(dir.path().join("idx")).unwrap();

    let opened = root().join("mzlab/web/esempi/FullScan-10min.mzML");
    let (fid, _) = st.pick(opened.clone()).unwrap();
    st.rpc(
        "lr_put",
        &json!({ "name": "FullScan-10min.mzML", "fid": fid }),
        &[],
    )
    .unwrap();
    let p = json!({ "name": "FullScan-10min.mzML", "title": "FullScan-10min.mzML", "pid": 71 });
    let a = app(&st, &p, &dir.path().join("a.mzpeak"));
    assert!(a.starts_with(b"PK"));
    assert!(
        a == cli(&opened, &dir.path().join("cli_a")),
        "an opened mzML"
    );
    assert_eq!(st.raw_progress(71).map(|p| (p.3, p.4)), Some((100, 100)));

    let q = json!({ "name": "FullScan-10min.mzML", "fmt": "mzml", "pid": 75 });
    let m = app(&st, &q, &dir.path().join("a.mzML"));
    assert!(
        m == cli_as("mzml", &opened, &dir.path().join("cli_m")),
        "an mzML written again"
    );

    let made = std::process::Command::new("python3")
        .arg("-I")
        .arg(root().join("tools/wiff_dad_mrm.py"))
        .arg(dir.path())
        .output()
        .expect("python3 writes the synthetic pair");
    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
    let wiff = dir.path().join("daddelay.wiff");
    let member = |n: &str| {
        let (fid, _) = st.pick(wiff.with_file_name(n)).unwrap();
        json!({ "name": n, "fid": fid })
    };
    let members = ["daddelay.wiff", "daddelay.wiff.scan"].map(member);
    let nat = json!({ "key": "k", "c": 0, "id": 0, "centroid": false, "members": members });
    st.rpc("lr_put", &json!({ "name": "nat", "nat": nat }), &[])
        .unwrap();
    let mzml = ask(&st, "nat2mzml", &json!({ "name": "nat", "pid": 72 }));
    let p = json!({ "name": "nat", "title": "daddelay.mzML", "mzml": mzml["id"], "pid": 73 });
    let b = app(&st, &p, &dir.path().join("b.mzpeak"));
    assert!(
        b == cli(&wiff, &dir.path().join("cli_b")),
        "the mzML of a maker's file"
    );

    let none = st.rpc("mzpeak", &json!({ "name": "other.mzML", "pid": 74 }), &[]);
    assert_eq!(none.err().map(|e| e.key), Some("err.session.fileNotFound"));
}
