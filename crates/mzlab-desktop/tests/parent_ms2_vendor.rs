//! The route `feat/grafo` with `kind: "parentms2"` and a vendor file sent as its members (base64) gives the `parentms2/1` bytes of
//! `mzlab_core::parentms2_set::check_set` opened as `mzlab-cli mol parent-ms2` opens it (`mzlab_lettori::open_sample`): each sample of the two-sample
//! `prodotto.wiff` (`tools/wiff_riferimento.py`) and the Agilent `synt.D` (`tools/agilent_sintetico.py`). The site leg is
//! `tests/test_parent_ms2_vendor_wasm.py` (`.wasm` = CLI). The same members given as files of the disk by number (`fid`: the `.wiff` pair registered as
//! the file dialog does, the `.D` as the folder dialog does, `State::pick_folder`) give the same bytes. Needs python3: skipped locally without it, fails in CI.
#[path = "shared/b64.rs"]
mod b64;

use b64::b64;
use mzlab_core::readers::{FileSet, Limits, Member};
use mzlab_desktop::rpc::Answer;
use mzlab_desktop::State;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Runs a synthetic-data script; false when python3 cannot (a failure in CI).
fn python(args: &[&str]) -> bool {
    let ok = Command::new("python3")
        .args(args)
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .status()
        .is_ok_and(|s| s.success());
    if !ok && std::env::var_os("GITHUB_ACTIONS").is_some() {
        panic!("python3 {args:?} must run in CI");
    }
    ok
}

/// The members of a dataset as `flow_set::members` names them: a folder leads its names, a `.wiff` brings its `.wiff.scan`.
fn members(p: &Path) -> Vec<(String, PathBuf)> {
    fn walk(d: &Path, prefix: &str, out: &mut Vec<(String, PathBuf)>) {
        let mut e: Vec<_> = std::fs::read_dir(d)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .collect();
        e.sort();
        for p in e {
            let n = format!("{prefix}/{}", p.file_name().unwrap().to_string_lossy());
            if p.is_dir() {
                walk(&p, &n, out);
            } else {
                out.push((n, p));
            }
        }
    }
    let name = p.file_name().unwrap().to_string_lossy().into_owned();
    let mut out = Vec::new();
    if p.is_dir() {
        walk(p, &name, &mut out);
    } else {
        out.push((name.clone(), p.to_path_buf()));
        let scan = PathBuf::from(format!("{}.scan", p.display()));
        if scan.is_file() {
            out.push((format!("{name}.scan"), scan));
        }
    }
    out
}

fn want(ds: &Path, sample: Option<u32>, scan: i64, card: Option<&str>) -> String {
    let fs = FileSet {
        members: members(ds)
            .into_iter()
            .map(|(name, p)| {
                let b = std::fs::read(p).unwrap();
                Member {
                    name,
                    dim: b.len() as u64,
                    data: Box::new(b),
                    sha1: None,
                }
            })
            .collect(),
    };
    let mut open = |fs, id| mzlab_lettori::open_sample(fs, &Limits::desktop(), id);
    let name = ds.file_name().unwrap().to_string_lossy().into_owned();
    mzlab_core::parentms2_set::check_set(fs, &mut open, &name, sample, scan, card).unwrap()
}

/// The members of `ds` as files of the disk: a folder through `State::pick_folder` (whose names must be those of `members`), else each file picked.
fn disk(st: &State, ds: &Path) -> Vec<serde_json::Value> {
    let named = members(ds);
    if ds.is_dir() {
        let got = st.pick_folder(ds).unwrap();
        let names: Vec<_> = got.iter().map(|(_, n, _)| n.clone()).collect();
        assert_eq!(
            names,
            named.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>()
        );
        return got
            .into_iter()
            .map(|(id, name, _)| json!({"name": name, "fid": id}))
            .collect();
    }
    named
        .into_iter()
        .map(|(name, p)| json!({"name": name, "fid": st.pick(p).unwrap().0}))
        .collect()
}

fn ask(st: &State, req: serde_json::Value) -> mzlab_core::Result<String> {
    match st.rpc(
        "feat/grafo",
        &json!({"kind": "parentms2", "request": req}),
        &[],
    )? {
        Answer::Text(t) => Ok(t),
        Answer::Bytes(_) => panic!("bytes"),
    }
}

fn app(
    st: &State,
    ds: &Path,
    sample: Option<u32>,
    scan: i64,
    card: Option<&str>,
) -> mzlab_core::Result<String> {
    let m: Vec<_> = members(ds)
        .into_iter()
        .map(|(name, p)| json!({"name": name, "data": b64(&std::fs::read(p).unwrap())}))
        .collect();
    let req = json!({"members": m, "file": ds.file_name().unwrap().to_string_lossy(), "scan": scan, "sample": sample, "card_sha256": card});
    match st.rpc(
        "feat/grafo",
        &json!({"kind": "parentms2", "request": req}),
        &[],
    )? {
        Answer::Text(t) => Ok(t),
        Answer::Bytes(_) => panic!("bytes"),
    }
}

#[test]
fn a_vendor_reference_ms2_answers_in_the_app_as_in_the_cli() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path().to_string_lossy().into_owned();
    if !python(&["tools/wiff_riferimento.py", &d])
        || !python(&["tools/agilent_sintetico.py", &d, "synt.D", "30"])
    {
        eprintln!("SKIP parent_ms2_vendor: python3 not available");
        return;
    }
    let st = State::new();
    let (wiff, agilent) = (dir.path().join("prodotto.wiff"), dir.path().join("synt.D"));
    let mut seen = Vec::new();
    for (ds, sample, scan) in [(&wiff, None, 2), (&wiff, Some(2), 2), (&agilent, None, 3)] {
        let w = want(ds, sample, scan, None);
        assert_eq!(app(&st, ds, sample, scan, None).unwrap(), w);
        seen.push(w);
    }
    assert_ne!(seen[0], seen[1], "the two samples differ");
    // the same datasets read from the disk by number
    for (k, (ds, sample, scan)) in [(&wiff, None, 2), (&wiff, Some(2), 2), (&agilent, None, 3)]
        .into_iter()
        .enumerate()
    {
        let name = ds.file_name().unwrap().to_string_lossy().into_owned();
        let req = json!({"members": disk(&st, ds), "file": name, "scan": scan, "sample": sample});
        assert_eq!(ask(&st, req).unwrap(), seen[k]);
    }
    let req = json!({"members": disk(&st, &wiff), "file": "prodotto.wiff", "scan": 99_999});
    assert_eq!(ask(&st, req).err().map(|e| e.key), Some("err.parent.scan"));
    let v: serde_json::Value = serde_json::from_str(&seen[0]).unwrap();
    assert_eq!(
        (
            v["source"]["hashed"].as_str(),
            v["source"]["sample"].as_i64()
        ),
        (Some("prodotto.wiff"), Some(1))
    );
    // the card's SHA-256 is the .wiff's alone
    let sha = mzlab_core::budget::sha256_hex(&std::fs::read(&wiff).unwrap());
    let same: serde_json::Value =
        serde_json::from_str(&app(&st, &wiff, None, 2, Some(&sha)).unwrap()).unwrap();
    assert_eq!(same["same_file"], true);
    let bad = app(&st, &wiff, None, 99_999, None);
    assert_eq!(bad.err().map(|e| e.key), Some("err.parent.scan"));
    let bad = app(&st, &wiff, Some(9), 2, None);
    assert_eq!(bad.err().map(|e| e.key), Some("err.sample.unknown"));
}
