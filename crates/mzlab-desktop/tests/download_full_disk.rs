//! A disk that fills up while a package is installed: the library and its record stay a pair, and the next try needs no network. A folder in the place of a file
//! makes its write fail as a full disk does.

use std::sync::atomic::AtomicBool;

use mzlab_desktop::download::*;
use mzlab_desktop::libraries::Folder;
use mzlab_desktop::update::{sha256_hex, Http};

#[allow(dead_code)] // each test file uses part of it
mod dl_serve;
use dl_serve::*;

const SIDE: &str = ".mzlab/invented-pos.mzlib.pkg.json";

fn package(version: &str, fill: u8, size: usize) -> (Package, Vec<Vec<u8>>) {
    let mut whole = b"MZLB\x01\x00\x01\x00".to_vec(); // version 1, minimum reader 1
    whole.resize(36, 0);
    whole.resize(size, fill);
    let pieces: Vec<Vec<u8>> = whole.chunks(1000).map(<[u8]>::to_vec).collect();
    let list = pieces.iter().enumerate().map(|(i, p)| Piece {
        file: format!("invented-pos/{i:03}.bin"),
        size: p.len() as u64,
        sha256: sha256_hex(p),
    });
    let pkg = Package {
        id: "invented-pos".into(),
        name: "Invented".into(),
        version: version.into(),
        sha256: sha256_hex(&whole),
        size: size as u64,
        reader_min: 1,
        spectra: 7,
        peaks: 70,
        polarity: 1,
        transport: None,
        index: None,
        full: None,
        pieces: list.collect(),
    };
    (pkg, pieces)
}

fn install(folder: &Folder, port: u16, pkg: &Package) -> Result<(), DlError> {
    let src = Http::with_base(&format!("http://127.0.0.1:{port}/"));
    download_package(folder, &src, pkg, &AtomicBool::new(false), &mut |_| ())
}

fn side(folder: &Folder) -> serde_json::Value {
    let n = folder.stat(SIDE).unwrap().size;
    serde_json::from_slice(&folder.read(SIDE, 0, n).unwrap()).unwrap()
}

/// The record names the version, the size, the hash and the date of the library beside it.
fn is_a_pair(folder: &Folder, pkg: &Package) {
    let (s, st) = (side(folder), folder.stat("invented-pos.mzlib").unwrap());
    let bytes = folder.read("invented-pos.mzlib", 0, st.size).unwrap();
    assert_eq!(sha256_hex(&bytes), pkg.sha256);
    assert_eq!(s["version"], pkg.version);
    assert_eq!(s["sha256"], pkg.sha256);
    assert_eq!(s["size"], st.size);
    assert_eq!(s["mtime"], st.mtime);
}

#[test]
fn no_room_for_the_record_leaves_the_old_library_and_its_record() {
    let t = tempfile::tempdir().unwrap();
    let folder = Folder::new(t.path().join("L"));
    let (old, bodies) = package("1", 1, 2500);
    install(&folder, serve(pieces_of(&old, bodies)).port, &old).unwrap();

    let (new, bodies) = package("2", 9, 2600);
    let srv = serve(pieces_of(&new, bodies));
    let block = t.path().join("L").join(format!("{SIDE}.new.part"));
    std::fs::create_dir(&block).unwrap();
    let e = install(&folder, srv.port, &new).unwrap_err();
    assert_eq!(e.key, "lib.dl.err.io");
    is_a_pair(&folder, &old);
    let left = folder.list(".mzlab").unwrap();
    assert!(
        left.iter().all(|f| !f.name.ends_with(".new")),
        "the assembled file gives its room back: {left:?}"
    );

    // room again: the verified pieces are enough
    std::fs::remove_dir(&block).unwrap();
    let asked = srv.hits.lock().unwrap().values().sum::<usize>();
    install(&folder, srv.port, &new).unwrap();
    assert_eq!(srv.hits.lock().unwrap().values().sum::<usize>(), asked);
    is_a_pair(&folder, &new);
    assert_eq!(folder.list(".mzlab").unwrap().len(), 1);
}

#[test]
fn a_first_install_without_room_for_the_record_installs_nothing() {
    let t = tempfile::tempdir().unwrap();
    let folder = Folder::new(t.path().join("L"));
    let (pkg, bodies) = package("1", 1, 2500);
    std::fs::create_dir_all(t.path().join("L").join(format!("{SIDE}.new.part"))).unwrap();
    install(&folder, serve(pieces_of(&pkg, bodies)).port, &pkg).unwrap_err();
    assert!(folder.list("").unwrap().is_empty());
    assert!(folder.stat(SIDE).is_err());
}
