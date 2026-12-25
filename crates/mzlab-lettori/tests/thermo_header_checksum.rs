#![cfg(feature = "thermo")]
//! A `.raw` whose head no longer matches the Adler-32 in its header (#5877) gives one `meta.headerChecksum` in `method/1.warnings`, the same text in the
//! native reader, the bare one and the one behind the page's session; every value read stays the same, and a sound file gives no such warning.
#![allow(clippy::indexing_slicing, clippy::unwrap_used)]

use mzlab_core::json::{parse, Value};
use mzlab_core::readers::{FileSet, Limits, Member};
use mzlab_lettori_wasm::session::Sessions;

mod common_thermo_hr;

fn set(b: Vec<u8>) -> FileSet {
    FileSet {
        members: vec![Member {
            name: "head.raw".into(),
            dim: b.len() as u64,
            data: Box::new(b),
            sha1: None,
        }],
    }
}

fn synthetic() -> Vec<u8> {
    let d = common_thermo_hr::folder("head_checksum");
    let f = d.join("hr.raw");
    common_thermo_hr::generate(&f, &["--scans", "6", "--peaks", "10", "--seed", "5"]);
    let b = std::fs::read(&f).unwrap();
    let _ = std::fs::remove_dir_all(&d);
    b
}

/// The `key`/`place` pairs of `warnings` in a method document.
fn checksum_notes(method: &str) -> Vec<String> {
    let v = parse(method.as_bytes()).unwrap();
    let Some(Value::Arr(w)) = v.get("warnings") else {
        return Vec::new();
    };
    w.iter()
        .filter(|x| x.get("key").and_then(|k| k.str()) == Some("meta.headerChecksum"))
        .map(|x| x.get("place").and_then(|p| p.str()).unwrap().to_string())
        .collect()
}

#[test]
fn a_changed_head_warns_the_same_everywhere_and_a_sound_file_does_not() {
    let sound = synthetic();
    let mut changed = sound.clone();
    // inside the unknown area of the header (bytes 268 to 327), which no value read depends on
    changed[300] ^= 0x5a;

    let mut ok = mzlab_lettori::open(set(sound.clone()), &Limits::sito()).unwrap();
    assert!(checksum_notes(&ok.method(0).unwrap()).is_empty());

    let mut native = mzlab_lettori::open(set(changed.clone()), &Limits::sito()).unwrap();
    let mut bare = mzlab_lettori::open_bare(set(changed.clone()), &Limits::sito()).unwrap();
    let mut sess = Sessions::default();
    let h = sess.insert(mzlab_lettori::open_bare(set(changed), &Limits::sito()).unwrap());

    let a = checksum_notes(&native.method(0).unwrap());
    assert_eq!(a.len(), 1, "{a:?}");
    assert!(
        a[0].starts_with("Header checksum: the file stores 0x"),
        "{}",
        a[0]
    );
    assert_eq!(a, checksum_notes(&bare.method(0).unwrap()));
    assert_eq!(a, checksum_notes(&sess.method(h, 0).unwrap()));

    // no value read changes
    let (i_ok, i_bad) = (
        ok.index(0).unwrap().to_vec(),
        native.index(0).unwrap().to_vec(),
    );
    assert_eq!(i_ok.len(), i_bad.len());
    for k in 0..i_ok.len() {
        assert_eq!(i_ok[k].rt, i_bad[k].rt);
        assert_eq!(i_ok[k].tic, i_bad[k].tic);
        assert_eq!(ok.scan(0, k).unwrap().mz, native.scan(0, k).unwrap().mz);
    }
}
