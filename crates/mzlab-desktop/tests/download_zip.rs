//! LIB-OFFLINE-ZIP: a package installed from the release zip (no network) gives the same file as the download, and a damaged zip installs nothing.

use std::sync::atomic::AtomicBool;

use mzlab_desktop::download::*;
use mzlab_desktop::libraries::Folder;
use mzlab_desktop::update::sha256_hex;

/// A slim package of 60 synthetic spectra, in pieces of 3000 bytes, with the complete file it must become.
fn package() -> (Package, Vec<Vec<u8>>, Vec<u8>) {
    use mzlab_lib::build::{build_in_memory, BuildOpts};
    let set: Vec<_> = (0..60usize)
        .map(|i| mzlab_lib::spec::Spectrum {
            prec: 150.0 + i as f64 * 1.7,
            pol: 1,
            mz: (0..10)
                .map(|k| 40.0 + k as f64 * 9.3 + (i % 5) as f64)
                .collect(),
            it: (0..10)
                .map(|k| 10.0 + ((i * 7 + k * 13) % 90) as f64)
                .collect(),
            meta: mzlab_lib::spec::Meta {
                name: format!("C{i}"),
                ..Default::default()
            },
            ..Default::default()
        })
        .collect();
    let slim = build_in_memory(
        &set,
        BuildOpts {
            slim: true,
            ..BuildOpts::default()
        },
    )
    .unwrap()
    .0;
    let full = build_in_memory(&set, BuildOpts::default()).unwrap().0;
    let pieces: Vec<Vec<u8>> = slim.chunks(3000).map(|c| c.to_vec()).collect();
    let pkg = Package {
        id: "mzlab-pos".into(),
        name: "mzLab ESI+".into(),
        version: "2026.12".into(),
        sha256: sha256_hex(&slim),
        size: slim.len() as u64,
        reader_min: 3,
        spectra: 60,
        peaks: 600,
        polarity: 1,
        transport: None,
        index: Some("rebuild".into()),
        full: Some(Full {
            size: full.len() as u64,
            sha256: sha256_hex(&full),
        }),
        pieces: pieces
            .iter()
            .enumerate()
            .map(|(i, p)| Piece {
                file: format!("mzlab-pos/{i:03}.bin"),
                size: p.len() as u64,
                sha256: sha256_hex(p),
            })
            .collect(),
    };
    (pkg, pieces, full)
}

fn zip_of(pkg: &Package, pieces: &[Vec<u8>]) -> Vec<u8> {
    let cat = serde_json::json!({"format": "libraries/2", "libraries": [pkg]}).to_string();
    let mut files: Vec<(String, Vec<u8>)> = vec![("catalogo.json".into(), cat.into_bytes())];
    for (p, b) in pkg.pieces.iter().zip(pieces) {
        files.push((p.file.clone(), b.clone()));
    }
    let refs: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(n, b)| (n.as_str(), b.as_slice()))
        .collect();
    mzlab_core::zip::zip_stored(&refs).unwrap()
}

#[test]
fn the_zip_installs_the_same_file_as_the_download() {
    let (pkg, pieces, full) = package();
    let dir = std::env::temp_dir().join(format!("mzlab-zip-ok-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let z = dir.join("mzLab-libraries-test.zip");
    std::fs::write(&z, zip_of(&pkg, &pieces)).unwrap();
    let lib = dir.join("libs");
    std::fs::create_dir_all(&lib).unwrap();
    let folder = Folder::new(lib.clone());
    let mut seen = 0;
    let (ids, zsha) =
        install_zip(&folder, &z, &AtomicBool::new(false), &mut |_| seen += 1).unwrap();
    assert_eq!(ids, ["mzlab-pos"]);
    assert_eq!(zsha, sha256_hex(&std::fs::read(&z).unwrap()));
    assert!(seen >= pkg.pieces.len());
    assert_eq!(
        sha256_hex(&std::fs::read(lib.join("mzlab-pos.mzlib")).unwrap()),
        sha256_hex(&full)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_wrong_piece_or_a_non_zip_installs_nothing() {
    let (pkg, mut pieces, _) = package();
    pieces[1][0] ^= 0xFF;
    let dir = std::env::temp_dir().join(format!("mzlab-zip-bad-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("libs")).unwrap();
    let z = dir.join("bad.zip");
    std::fs::write(&z, zip_of(&pkg, &pieces)).unwrap();
    let folder = Folder::new(dir.join("libs"));
    let e = install_zip(&folder, &z, &AtomicBool::new(false), &mut |_| {}).unwrap_err();
    assert_eq!(e.key, "lib.dl.err.hash");
    assert!(!dir.join("libs/mzlab-pos.mzlib").exists());
    let t = dir.join("text.zip");
    std::fs::write(&t, b"not a zip at all, just text").unwrap();
    assert_eq!(
        install_zip(&folder, &t, &AtomicBool::new(false), &mut |_| {})
            .unwrap_err()
            .key,
        "lib.dl.err.catalog"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
