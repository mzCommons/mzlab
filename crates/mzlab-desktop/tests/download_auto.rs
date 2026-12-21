//! The weekly update of the installed packages (LIB-UPDATE-AUTO, #5928) against a local HTTP server: one catalog check a week, only for packages that are
//! installed and whose file changed, nothing when the switch is off, a failed or cancelled update keeps the old file, leftovers older than a week are swept.

use std::fs;
use std::time::{Duration, SystemTime};

use mzlab_desktop::download::auto::{self, AutoState, WEEK_MS};
use mzlab_desktop::download::*;
use mzlab_desktop::libraries::Folder;
use mzlab_desktop::update::{sha256_hex, Http};

#[allow(dead_code)] // each test file uses part of it
mod dl_serve;
use dl_serve::*;

const DAY: i64 = 24 * 3600 * 1000;
const T0: i64 = 1_800_000_000_000;

fn package(id: &str, version: &str, fill: u8) -> (Package, Vec<Vec<u8>>) {
    let mut whole = b"MZLB".to_vec();
    whole.extend_from_slice(&[1, 0, 1, 0]);
    whole.resize(36, 0);
    whole.resize(2500, fill);
    let pieces: Vec<Vec<u8>> = whole.chunks(1000).map(|c| c.to_vec()).collect();
    let pkg = Package {
        id: id.into(),
        name: id.into(),
        version: version.into(),
        sha256: sha256_hex(&whole),
        size: whole.len() as u64,
        reader_min: 1,
        spectra: 7,
        peaks: 70,
        polarity: 1,
        transport: None,
        index: None,
        full: None,
        pieces: pieces
            .iter()
            .enumerate()
            .map(|(i, p)| Piece {
                file: format!("{id}/{i:03}.bin"),
                size: p.len() as u64,
                sha256: sha256_hex(p),
            })
            .collect(),
    };
    (pkg, pieces)
}

/// A server with the catalog and the pieces of every package given.
fn site(pkgs: &[(Package, Vec<Vec<u8>>)]) -> Server {
    let cat = serde_json::json!({"format": "libraries/2", "libraries": pkgs.iter().map(|p| &p.0).collect::<Vec<_>>()})
        .to_string()
        .into_bytes();
    let mut files = std::collections::HashMap::new();
    for (p, bodies) in pkgs {
        for (pc, b) in p.pieces.iter().zip(bodies) {
            files.insert(format!("/static/librerie/{}", pc.file), b.clone());
        }
    }
    serve(Box::new(move |path, _| {
        if path == "/static/librerie/catalogo.json" {
            Reply::Body(cat.clone())
        } else {
            files
                .get(path)
                .cloned()
                .map_or(Reply::Status(404), Reply::Body)
        }
    }))
}

fn http(port: u16) -> Http {
    Http::with_base(&format!("http://127.0.0.1:{port}/"))
}

fn install(folder: &Folder, port: u16, pkg: &Package) {
    download_package(folder, &http(port), pkg, &no_cancel(), &mut |_| {}).unwrap();
}

fn catalog_hits(srv: &Server) -> usize {
    *srv.hits
        .lock()
        .unwrap()
        .get("/static/librerie/catalogo.json")
        .unwrap_or(&0)
}

#[test]
fn one_check_a_week_names_only_the_installed_packages_that_changed() {
    let t = tempfile::tempdir().unwrap();
    let folder = Folder::new(t.path().join("L"));
    let (v1, b1) = package("massbank-pos", "1", 1);
    let (other, other_b) = package("gnps-pos", "1", 3);
    let old = site(&[(v1.clone(), b1)]);
    install(&folder, old.port, &v1);
    // the site now has version 2 of the installed package and one the user never downloaded
    let (v2, b2) = package("massbank-pos", "2", 9);
    let srv = site(&[(v2.clone(), b2), (other, other_b)]);
    let src = http(srv.port);

    let p = auto::plan(&folder, &src, T0);
    assert_eq!(
        (p.skipped.as_str(), p.ids.clone()),
        ("", vec!["massbank-pos".to_string()])
    );
    assert_eq!(catalog_hits(&srv), 1);
    assert_eq!(auto::read_state(&folder), AutoState { checked: T0 });
    // a day and six days later: no network call at all
    for d in [1, 6] {
        let p = auto::plan(&folder, &src, T0 + d * DAY);
        assert_eq!((p.skipped.as_str(), p.ids.is_empty()), ("recent", true));
    }
    assert_eq!(catalog_hits(&srv), 1, "no catalog request inside the week");
    // after the week it asks again; once the new file is installed nothing is left to do
    assert_eq!(
        auto::plan(&folder, &src, T0 + WEEK_MS).ids,
        ["massbank-pos"]
    );
    assert_eq!(catalog_hits(&srv), 2);
    install(&folder, srv.port, &v2);
    let p = auto::plan(&folder, &src, T0 + 2 * WEEK_MS);
    assert_eq!((p.skipped.as_str(), p.ids.is_empty()), ("", true));
    assert_eq!(catalog_hits(&srv), 3);
}

#[test]
fn an_empty_folder_makes_no_network_call() {
    let t = tempfile::tempdir().unwrap();
    let folder = Folder::new(t.path().join("L"));
    let (v2, b2) = package("massbank-pos", "2", 9);
    let srv = site(&[(v2.clone(), b2)]);
    let src = http(srv.port);
    // nothing installed: nothing to update, and the week is not used up
    assert_eq!(auto::plan(&folder, &src, T0).skipped, "none");
    assert_eq!(auto::read_state(&folder).checked, 0);
    assert_eq!(catalog_hits(&srv), 0);
}

#[test]
fn an_off_switch_saved_by_an_earlier_version_is_ignored() {
    let t = tempfile::tempdir().unwrap();
    let folder = Folder::new(t.path().join("L"));
    let (v1, b1) = package("massbank-pos", "1", 1);
    install(&folder, site(&[(v1.clone(), b1)]).port, &v1);
    let (v2, b2) = package("massbank-pos", "2", 9);
    let srv = site(&[(v2.clone(), b2)]);
    let src = http(srv.port);
    // the file of the old window: update switched off, last check long ago
    let old = br#"{"v":1,"on":false,"checked":5}"#;
    folder
        .put(".mzlab/autoupdate.json", 0, old.len() as u64, old)
        .unwrap();
    assert_eq!(auto::read_state(&folder).checked, 5);
    assert_eq!(auto::plan(&folder, &src, T0).ids, ["massbank-pos"]);
    assert_eq!(auto::read_state(&folder), AutoState { checked: T0 });
    let text = fs::read_to_string(t.path().join("L/.mzlab/autoupdate.json")).unwrap();
    assert!(
        !text.contains("\"on\""),
        "the saved file has no switch: {text}"
    );
}

#[test]
fn the_update_asks_only_the_site_it_was_given() {
    let t = tempfile::tempdir().unwrap();
    let folder = Folder::new(t.path().join("L"));
    let (v1, b1) = package("massbank-pos", "1", 1);
    install(&folder, site(&[(v1.clone(), b1)]).port, &v1);
    let (v2, b2) = package("massbank-pos", "2", 9);
    let srv = site(&[(v2.clone(), b2)]);
    let src = http(srv.port);
    let ids = auto::plan(&folder, &src, T0).ids;
    assert_eq!(ids, ["massbank-pos"]);
    download_package(&folder, &src, &v2, &no_cancel(), &mut |_| {}).unwrap();
    let hits = srv.hits.lock().unwrap();
    assert!(!hits.is_empty());
    assert!(
        hits.keys().all(|p| p.starts_with("/static/librerie/")),
        "a request left the library folder of the site: {:?}",
        hits.keys()
    );
}

#[test]
fn a_server_that_answers_with_an_error_counts_as_a_check_and_a_missing_connection_does_not() {
    let t = tempfile::tempdir().unwrap();
    let folder = Folder::new(t.path().join("L"));
    let (v1, b1) = package("massbank-pos", "1", 1);
    let ok = site(&[(v1.clone(), b1)]);
    install(&folder, ok.port, &v1);
    let off = Http::with_base("http://127.0.0.1:1/");
    let p = auto::plan(&folder, &off, T0);
    assert_eq!(p.skipped, "offline");
    assert_eq!(
        auto::read_state(&folder).checked,
        0,
        "offline does not use up the week"
    );
    let broken = serve(Box::new(|_, _| Reply::Status(500)));
    let p = auto::plan(&folder, &http(broken.port), T0);
    assert_eq!((p.skipped.as_str(), p.ids.is_empty()), ("error", true));
    assert_eq!(auto::read_state(&folder).checked, T0);
}

#[test]
fn a_failed_or_cancelled_update_keeps_the_old_file() {
    let t = tempfile::tempdir().unwrap();
    let folder = Folder::new(t.path().join("L"));
    let (v1, b1) = package("massbank-pos", "1", 1);
    let first = site(&[(v1.clone(), b1.clone())]);
    install(&folder, first.port, &v1);
    let before = fs::read(t.path().join("L/massbank-pos.mzlib")).unwrap();
    let (v2, b2) = package("massbank-pos", "2", 9);
    // the second piece never arrives: the catalog is served, the piece is not
    let (cat, pieces) = (
        serde_json::json!({"format": "libraries/2", "libraries": [&v2]})
            .to_string()
            .into_bytes(),
        b2.clone(),
    );
    let v2c = v2.clone();
    let srv = serve(Box::new(move |path, _| {
        if path == "/static/librerie/catalogo.json" {
            Reply::Body(cat.clone())
        } else if path == format!("/static/librerie/{}", v2c.pieces[1].file) {
            Reply::Drop
        } else {
            v2c.pieces
                .iter()
                .zip(&pieces)
                .find(|(p, _)| path == format!("/static/librerie/{}", p.file))
                .map_or(Reply::Status(404), |(_, b)| Reply::Body(b.clone()))
        }
    }));
    let src = http(srv.port);
    let ids = auto::plan(&folder, &src, T0).ids;
    assert_eq!(ids, ["massbank-pos"]);
    let e = download_package(&folder, &src, &v2, &no_cancel(), &mut |_| {}).unwrap_err();
    assert_eq!(e.key, "lib.dl.err.offline");
    assert_eq!(
        fs::read(t.path().join("L/massbank-pos.mzlib")).unwrap(),
        before,
        "the old package stays"
    );
    // the next call inside the week does not try again by itself
    assert_eq!(auto::plan(&folder, &src, T0 + DAY).skipped, "recent");
    // a cancel between the pieces: same
    let good = site(&[(v2.clone(), b2)]);
    let cancel = std::sync::atomic::AtomicBool::new(false);
    let e = download_package(&folder, &http(good.port), &v2, &cancel, &mut |p| {
        if p.piece == 1 {
            cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    })
    .unwrap_err();
    assert_eq!(e.key, "lib.dl.err.cancelled");
    assert_eq!(
        fs::read(t.path().join("L/massbank-pos.mzlib")).unwrap(),
        before
    );
}

#[test]
fn leftovers_older_than_a_week_are_swept_and_nothing_else() {
    let t = tempfile::tempdir().unwrap();
    let folder = Folder::new(t.path().join("L"));
    let meta = t.path().join("L/.mzlab");
    fs::create_dir_all(&meta).unwrap();
    let aged = |name: &str, days: u64| {
        let p = meta.join(name);
        fs::write(&p, b"x").unwrap();
        let f = fs::OpenOptions::new().write(true).open(&p).unwrap();
        let t = SystemTime::UNIX_EPOCH + Duration::from_millis(T0 as u64)
            - Duration::from_secs(days * 86400);
        f.set_modified(t).unwrap();
    };
    for n in ["a.000.piece", "a.new", "b.mgf.part", "c.msp.import.tmp"] {
        aged(n, 8);
    }
    aged("a.001.piece", 2); // still fresh: a download may be resumed
    aged("a.mzlib", 30); // an index, not a leftover
    aged("a.mzlib.pkg.json", 30);
    aged("autoupdate.json", 30);
    assert_eq!(auto::sweep(&folder, T0), 4);
    let mut left: Vec<String> = fs::read_dir(&meta)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    left.sort();
    assert_eq!(
        left,
        [
            "a.001.piece",
            "a.mzlib",
            "a.mzlib.pkg.json",
            "autoupdate.json"
        ]
    );
}
