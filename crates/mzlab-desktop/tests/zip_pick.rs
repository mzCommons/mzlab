//! A `.zip` given to the app by path (`State::pick_zip`, docs/agenti/zip-open.md): its mass-spectrometry files are registered, a `.d` folder keeps its path from the folder, the rest is left out,
//! and an archive with no known file is `err.zip.noKnown`. The archive here is made with the engine's own stored-zip writer.

use mzlab_core::zip::zip_stored;
use mzlab_desktop::{opening, State};

#[test]
fn the_files_of_a_zip_are_registered_with_the_names_the_page_shows() {
    let t = tempfile::tempdir().unwrap();
    let z = zip_stored(&[
        ("run/a.mzML", b"<mzML></mzML>"),
        ("run/S1.d/AcqData/MSScan.bin", b"scan"),
        ("run/notes.txt", b"text"),
    ])
    .unwrap();
    let p = t.path().join("c.zip");
    std::fs::write(&p, z).unwrap();
    assert!(opening::is_zip(&p) && opening::is_openable(&p));
    let got = State::new().pick_zip(&p).unwrap();
    let names: Vec<(&str, u64)> = got.iter().map(|(_, n, s)| (n.as_str(), *s)).collect();
    assert_eq!(names, [("a.mzML", 13), ("S1.d/AcqData/MSScan.bin", 4)]);
}

#[test]
fn a_zip_with_only_text_is_refused_by_name() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("t.zip");
    std::fs::write(&p, zip_stored(&[("a.txt", b"x")]).unwrap()).unwrap();
    let e = State::new().pick_zip(&p).unwrap_err();
    assert_eq!(e.key, "err.zip.noKnown");
}

#[test]
fn the_archives_of_a_folder_open_like_the_files_they_hold() {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join("download");
    std::fs::create_dir_all(dir.join("S2.d")).unwrap();
    let good = zip_stored(&[("a.mzML", b"<mzML></mzML>"), ("S1.d/x.bin", b"scan")]).unwrap();
    let named = zip_stored(&[("c.mzML", b"<mzML></mzML>")]).unwrap();
    for (name, bytes) in [
        ("data.zip", good.as_slice()),
        ("b.mzML", b"<mzML/>"),
        ("bad.zip", b"no archive"),
        // an archive under the name of a run, and a file of that name that is none
        ("S3.raw", &named),
        ("S4.raw", b"no archive"),
        // a file of a run, and what macOS leaves beside a file
        ("S2.d/method.zip", &good),
        ("._data.zip", b"fork"),
    ] {
        std::fs::write(dir.join(name), bytes).unwrap();
    }
    let got = State::new().pick_tree(&dir).unwrap();
    let names: Vec<String> = got
        .into_iter()
        .map(|r| match r {
            Ok((_, n, _)) => n,
            Err((p, e)) => format!("{} {}", p.file_name().unwrap().to_string_lossy(), e.key),
        })
        .collect();
    let want = [
        "download/._data.zip",
        "download/S2.d/method.zip",
        "c.mzML",
        "download/S4.raw",
        "download/b.mzML",
        "bad.zip err.zip.bad",
        "a.mzML",
        "S1.d/x.bin",
    ];
    assert_eq!(names, want);
}
