//! A slim package (no Flash index in the download) against the local HTTP server of `dl_serve`: completed after the check, compared with the file the catalog names.

use mzlab_desktop::download::*;
use mzlab_desktop::libraries::Folder;
use mzlab_desktop::update::{sha256_hex, Http};

#[allow(dead_code)] // each test file uses part of it
mod dl_serve;
use dl_serve::*;

/// 120 synthetic spectra as a slim package of small pieces, the complete file it must become and the pieces' bytes.
fn slim_package() -> (Package, Vec<Vec<u8>>, Vec<u8>) {
    use mzlab_lib::build::{build_in_memory, BuildOpts};
    let mut set = Vec::new();
    for i in 0..120usize {
        let prec = 150.0 + i as f64 * 1.7;
        let mz: Vec<f64> = (0..12)
            .map(|k| 40.0 + k as f64 * 9.3 + (i % 5) as f64)
            .collect();
        let it: Vec<f64> = (0..12)
            .map(|k| 10.0 + ((i * 7 + k * 13) % 90) as f64)
            .collect();
        set.push(mzlab_lib::spec::Spectrum {
            prec,
            pol: 1,
            mz,
            it,
            meta: mzlab_lib::spec::Meta {
                name: format!("C{i}"),
                ..Default::default()
            },
            ..Default::default()
        });
    }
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
    let pieces: Vec<Vec<u8>> = slim.chunks(4000).map(|c| c.to_vec()).collect();
    let pkg = Package {
        id: "mzlab-pos".into(),
        name: "mzLab ESI+".into(),
        version: "2026.12".into(),
        sha256: sha256_hex(&slim),
        size: slim.len() as u64,
        reader_min: 3,
        spectra: 120,
        peaks: 1440,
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

/// A slim package (no Flash index in the download) is completed after the check, compared with the file the catalog names, and recorded as that file.
#[test]
fn a_slim_package_gets_its_index_and_is_checked_against_the_full_file() {
    use mzlab_lib::read::{Library, CACHE_BYTES};
    use mzlab_lib::search::{flash_scores, FlashMode, Query};
    let (pkg, pieces, full) = slim_package();
    let srv = serve(pieces_of(&pkg, pieces.clone()));
    let t = tempfile::tempdir().unwrap();
    let folder = Folder::new(t.path().join("L"));
    let (mut phases, mut fracs) = (Vec::new(), Vec::new());
    let src = Http::with_base(&format!("http://127.0.0.1:{}/", srv.port));
    download_package(&folder, &src, &pkg, &no_cancel(), &mut |p| {
        phases.push(p.phase);
        fracs.extend(p.frac);
    })
    .unwrap();
    phases.dedup();
    assert_eq!(phases, [None, Some("unpack"), Some("index")]);
    assert!(fracs.is_sorted() && fracs[0] == 0.0 && *fracs.last().unwrap() <= 1.0);
    let got = std::fs::read(t.path().join("L/mzlab-pos.mzlib")).unwrap();
    assert_eq!(got, full, "the installed file is the complete build");
    let side: serde_json::Value = serde_json::from_slice(
        &std::fs::read(t.path().join("L/.mzlab/mzlab-pos.mzlib.pkg.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(side["sha256"], sha256_hex(&full));
    assert_eq!(side["size"], full.len());
    assert!(!t.path().join("L/.mzlab/mzlab-pos.scratch").exists());
    let lib = Library::open(got.as_slice(), CACHE_BYTES).unwrap();
    lib.verify().unwrap();
    let (mz, it) = lib.peaks(3).unwrap();
    let q = Query::new(lib.rec(3).unwrap().prec, 1, &mz, &it).unwrap();
    assert!(!flash_scores(
        &lib,
        &q,
        FlashMode::Open,
        0.02,
        std::slice::from_ref(&(0..lib.n_spectra()))
    )
    .unwrap()
    .is_empty());
}

/// A catalog whose `full` is not what the rebuild gives: nothing is installed.
#[test]
fn a_catalog_with_a_wrong_full_hash_installs_nothing() {
    let (mut pkg, pieces, full) = slim_package();
    let srv = serve(pieces_of(&pkg, pieces));
    let src = Http::with_base(&format!("http://127.0.0.1:{}/", srv.port));
    pkg.full = Some(Full {
        size: full.len() as u64,
        sha256: "0".repeat(64),
    });
    let t2 = tempfile::tempdir().unwrap();
    let folder2 = Folder::new(t2.path().join("L"));
    let e = download_package(&folder2, &src, &pkg, &no_cancel(), &mut |_| {}).unwrap_err();
    assert_eq!(e.key, "lib.dl.err.hash");
    assert!(!t2.path().join("L/mzlab-pos.mzlib").exists());
    assert!(!t2.path().join("L/.mzlab/mzlab-pos.new").exists());
}

fn compressed() -> (Package, Vec<u8>, Vec<u8>) {
    use mzlab_lib::sha256::sha256;
    let (mut pkg, pieces, full) = slim_package();
    let slim = pieces.concat();
    let len = (slim.len() as u32).to_le_bytes();
    let hash = sha256(&[&slim]);
    let recipe = [&[0u8][..], &len, &slim].concat();
    let (method, frame) = mzlab_lib::codec::compress(&recipe);
    assert_eq!(method, 1);
    let bytes = [
        b"MZLT\x01\0\0\0".as_slice(),
        &len,
        &hash,
        &(frame.len() as u32).to_le_bytes(),
        &(recipe.len() as u32).to_le_bytes(),
        &len,
        &hash,
        &frame,
    ]
    .concat();
    let size = bytes.len() as u64;
    assert!(size < pkg.size);
    let sha256 = sha256_hex(&bytes);
    let mut wire = pkg.clone();
    wire.pieces = vec![Piece {
        file: format!("{}/zstd/000.bin", pkg.id),
        size,
        sha256: sha256.clone(),
    }];
    pkg.transport = Some(Transport {
        format: "mzlt/1".into(),
        size,
        sha256,
        pieces: wire.pieces.clone(),
    });
    (pkg, bytes, full)
}

#[test]
fn transport_is_checked_before_the_same_index_is_built() {
    let (mut pkg, bytes, full) = compressed();
    let mut wire = pkg.clone();
    wire.pieces
        .clone_from(&pkg.transport.as_ref().unwrap().pieces);
    let size = bytes.len() as u64;
    let srv = serve(pieces_of(&wire, vec![bytes]));
    let t = tempfile::tempdir().unwrap();
    let folder = Folder::new(t.path().join("L"));
    let src = Http::with_base(&format!("http://127.0.0.1:{}/", srv.port));
    download_package(&folder, &src, &pkg, &no_cancel(), &mut |p| {
        assert_eq!(p.total, size)
    })
    .unwrap();
    pkg.sha256 = "0".repeat(64);
    assert!(download_package(&folder, &src, &pkg, &no_cancel(), &mut |_| {}).is_err());
    assert_eq!(
        std::fs::read(t.path().join("L/mzlab-pos.mzlib")).unwrap(),
        full
    );
}

fn scores(bytes: &[u8]) -> Vec<(u32, u64, u32)> {
    use mzlab_lib::read::{Library, CACHE_BYTES};
    use mzlab_lib::search::{flash_scores, FlashMode, Query};
    let lib = Library::open(bytes, CACHE_BYTES).unwrap();
    lib.verify().unwrap();
    let (mz, it) = lib.peaks(3).unwrap();
    let q = Query::new(lib.rec(3).unwrap().prec, 1, &mz, &it).unwrap();
    flash_scores(
        &lib,
        &q,
        FlashMode::Open,
        0.02,
        std::slice::from_ref(&(0..lib.n_spectra())),
    )
    .unwrap()
    .into_iter()
    .map(|h| (h.index, h.score.to_bits(), h.pairs))
    .collect()
}

#[test]
fn compressed_resume_reuses_only_verified_pieces_and_preserves_search_results() {
    use std::sync::atomic::Ordering;
    let (mut pkg, bytes, full) = compressed();
    let parts: Vec<_> = bytes
        .chunks(bytes.len().div_ceil(3))
        .map(<[u8]>::to_vec)
        .collect();
    let mut wire = pkg.clone();
    wire.pieces = parts
        .iter()
        .enumerate()
        .map(|(i, b)| Piece {
            file: format!("{}/zstd/{i:03}.bin", pkg.id),
            size: b.len() as u64,
            sha256: sha256_hex(b),
        })
        .collect();
    pkg.transport
        .as_mut()
        .unwrap()
        .pieces
        .clone_from(&wire.pieces);
    let mut stale = parts[1].clone();
    stale[0] ^= 1;
    let srv = serve(pieces_of(&wire, parts));
    let src = Http::with_base(&format!("http://127.0.0.1:{}/", srv.port));
    let dir = tempfile::tempdir().unwrap();
    let folder = Folder::new(dir.path().to_path_buf());
    let file = dir.path().join("mzlab-pos.mzlib");
    std::fs::write(&file, b"previous").unwrap();

    let mut broken = pkg.clone();
    broken.transport.as_mut().unwrap().size += 1;
    assert_eq!(
        download_package(&folder, &src, &broken, &no_cancel(), &mut |_| {})
            .unwrap_err()
            .key,
        "lib.dl.err.catalog"
    );
    assert!(srv.hits.lock().unwrap().is_empty());

    let stop = no_cancel();
    let err = download_package(&folder, &src, &pkg, &stop, &mut |p| {
        assert_eq!(p.total, bytes.len() as u64);
        if p.piece == 2 {
            stop.store(true, Ordering::Relaxed);
        }
    })
    .unwrap_err();
    assert_eq!(err.key, "lib.dl.err.cancelled");
    assert_eq!(std::fs::read(&file).unwrap(), b"previous");
    std::fs::write(dir.path().join(".mzlab/mzlab-pos.001.piece"), stale).unwrap();
    download_package(&folder, &src, &pkg, &no_cancel(), &mut |_| {}).unwrap();
    let hits = srv.hits.lock().unwrap();
    for (piece, count) in wire.pieces.iter().zip([1, 2, 1]) {
        assert_eq!(hits[&format!("/static/librerie/{}", piece.file)], count);
    }
    let installed = std::fs::read(file).unwrap();
    assert_eq!(installed, full);
    let expected = scores(&full);
    assert!(!expected.is_empty());
    assert_eq!(scores(&installed), expected);
}
