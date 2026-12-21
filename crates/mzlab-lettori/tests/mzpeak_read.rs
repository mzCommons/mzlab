//! The module `mzpeak` reads mzPeak 0.9 (docs/agenti/readers-mzpeak.md). The archives in `tests/data/mzpeak` come from pyarrow (`tests/mzpeak_fixtures.py`, values by formula):
//! the point layout with null marking, the chunk layout (delta and basic encodings), an unpacked folder and an archive of a version this reader was not written for.
//! The official examples of the format run when `MZPEAK_EXAMPLES` names a folder with them (they are not in this repository).
#![cfg(feature = "mzpeak")]

mod common;

use common::{file_set, written_mzml};
use mzlab_core::error::Result;
use mzlab_core::readers::{FileSet, Limits, Member, Reader};

const POINT: &[u8] = include_bytes!("data/mzpeak/synth_point.mzpeak");
const CHUNKED: &[u8] = include_bytes!("data/mzpeak/synth_chunked.mzpeak");
const FUTURE: &[u8] = include_bytes!("data/mzpeak/synth_future.mzpeak");
const ZSTD: &[u8] = include_bytes!("data/mzpeak/synth_zstd.mzpeak");

fn open(name: &str, b: &[u8]) -> Result<Box<dyn Reader>> {
    mzlab_lettori::open(file_set(name, b.to_vec()), &Limits::sito())
}

fn close(a: &[f64], b: &[f64]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-9)
}

/// The four spectra the generator writes.
fn check(l: &mut dyn Reader, what: &str) {
    assert_eq!(l.samples()[0].scansioni, 4, "{what}");
    let want: [(&[f64], &[f32]); 4] = [
        (
            &[99.9, 100.0, 100.1, 100.2, 100.3],
            &[0.0, 10.0, 20.0, 10.0, 0.0],
        ),
        (&[150.25, 250.5, 350.75], &[100.0, 300.0, 200.0]),
        (&[120.5, 220.5, 320.5, 420.5], &[5.0, 50.0, 25.0, 10.0]),
        (
            &[200.0, 200.5, 201.0, 201.5, 202.0],
            &[1.0, 2.0, 3.0, 2.0, 1.0],
        ),
    ];
    for (k, (mz, it)) in want.iter().enumerate() {
        let s = l.scan(0, k).unwrap();
        assert!(close(&s.mz, mz), "{what} scan {k}: {:?}", s.mz);
        assert_eq!(s.intensity, *it, "{what} scan {k}");
        assert_eq!(s.id, format!("scan={}", k + 1), "{what}");
        assert!(
            (s.rt - 0.1 * (k + 1) as f64).abs() < 1e-9,
            "{what} scan {k}: {}",
            s.rt
        );
        assert_eq!(s.level, [1, 2, 1, 1][k], "{what}");
        assert_eq!(s.polarity, if k == 3 { -1 } else { 1 }, "{what}");
    }
    let s = l.scan(0, 1).unwrap();
    assert!(
        s.precursor.is_some_and(|p| (p - 250.5).abs() < 1e-4),
        "{what}: {:?}",
        s.precursor
    );
    let tic = l.chromatogram(0, "TIC").unwrap();
    assert!(close(&tic.time, &[0.1, 0.2, 0.3, 0.4]), "{what}");
    assert_eq!(tic.intensity, [30.0, 600.0, 110.0, 9.0]);
}

#[test]
fn the_point_layout_is_read_and_null_marked_ends_are_filled() {
    check(&mut *open("run.mzpeak", POINT).unwrap(), "point");
}

#[test]
fn the_chunk_layout_gives_the_same_spectra() {
    check(&mut *open("run.mzpeak", CHUNKED).unwrap(), "chunked");
}

#[test]
fn zstd_pages_are_read() {
    check(&mut *open("run.mzpeak", ZSTD).unwrap(), "zstd");
}

#[test]
fn an_unpacked_archive_is_read_whatever_the_folder_is_called() {
    let dir =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/mzpeak/synth_unpacked");
    let mut members = Vec::new();
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        let b = std::fs::read(&p).unwrap();
        members.push(Member {
            name: format!("anything/{}", p.file_name().unwrap().to_string_lossy()),
            dim: b.len() as u64,
            data: Box::new(b),
            sha1: None,
        });
    }
    check(
        &mut *mzlab_lettori::open(FileSet { members }, &Limits::sito()).unwrap(),
        "unpacked",
    );
}

#[test]
fn another_version_is_opened_with_a_note_not_refused() {
    let mut l = open("run.mzpeak", FUTURE).unwrap();
    check(&mut *l, "future");
    let out = String::from_utf8(written_mzml(&mut l)).unwrap();
    assert!(
        out.contains("mzPeak note") && out.contains("7.3.0"),
        "the note of the version is missing"
    );
    let mut ok = open("run.mzpeak", POINT).unwrap();
    assert!(!String::from_utf8(written_mzml(&mut ok))
        .unwrap()
        .contains("mzPeak note"));
}

#[test]
fn the_mzml_written_has_the_arrays() {
    let mut l = open("run.mzpeak", CHUNKED).unwrap();
    let out = String::from_utf8(written_mzml(&mut l)).unwrap();
    assert_eq!(out.matches("<spectrum ").count(), 4);
    assert!(
        out.contains("<binaryDataArray") && !out.contains("MS:1002841"),
        "the arrays are in the mzML and the placeholders do not travel"
    );
}

#[test]
fn files_that_are_not_mzpeak_are_refused_with_the_format_message() {
    for bytes in [
        vec![0u8; 100],
        b"PK\x03\x04 not an archive".to_vec(),
        POINT[..POINT.len() / 2].to_vec(),
    ] {
        let e = open("run.mzpeak", &bytes).err().expect("must be refused");
        assert!(
            e.key.starts_with("err.file.") || e.key.starts_with("err.zip."),
            "{}",
            e.key
        );
    }
}

#[test]
fn damaged_archives_never_panic() {
    // every byte of a stretch of the archive flipped, one at a time: an error or a read, never a panic
    for src in [POINT, CHUNKED] {
        for at in (0..src.len()).step_by(19) {
            let mut b = src.to_vec();
            b[at] ^= 0xFF;
            if let Ok(mut l) = open("run.mzpeak", &b) {
                for k in 0..l.samples()[0].scansioni {
                    let _ = l.scan(0, k);
                }
            }
        }
    }
}

/// The official examples, compared with the mzML of the same run (`small.mzML` in the same folder).
#[test]
fn the_official_examples_match_their_mzml() {
    let Ok(dir) = std::env::var("MZPEAK_EXAMPLES") else {
        return;
    };
    let r = mzlab_core::mzml::read(std::io::BufReader::new(
        std::fs::File::open(format!("{dir}/small.mzML")).unwrap(),
    ))
    .unwrap();
    for name in ["small.mzpeak", "small.chunked.mzpeak"] {
        let mut a = open(name, &std::fs::read(format!("{dir}/{name}")).unwrap())
            .unwrap_or_else(|e| panic!("{name}: {}", e.key));
        assert_eq!(a.samples()[0].scansioni, r.spectra.len(), "{name}");
        for (k, y) in r.spectra.iter().enumerate() {
            let x = a.scan(0, k).unwrap();
            assert_eq!(
                (x.level, x.polarity, &x.id),
                (y.level, y.polarity, &y.id),
                "{name} scan {k}"
            );
            assert!((x.rt - y.rt).abs() < 1e-6, "{name} scan {k}");
            assert_eq!(
                x.precursor.map(|v| (v * 1e4).round()),
                y.precursor.map(|v| (v * 1e4).round()),
                "{name} scan {k}"
            );
            // zero runs are stripped in the mzPeak profile data: the points that are not zero are the same
            let nz = |m: &[f64], i: &[f32]| -> Vec<(f64, f32)> {
                m.iter()
                    .copied()
                    .zip(i.iter().copied())
                    .filter(|p| p.1 > 0.0)
                    .collect()
            };
            let (xn, yn) = (nz(&x.mz, &x.intensity), nz(&y.mz, &y.intensity));
            assert_eq!(xn.len(), yn.len(), "{name} scan {k}");
            assert!(
                xn.iter().zip(&yn).all(|(p, q)| (p.0 - q.0).abs() < 1e-6
                    && (p.1 - q.1).abs() <= 1e-3 * q.1.abs() + 1e-3),
                "{name} scan {k}"
            );
        }
        let c = a.chromatograms(0).unwrap();
        let tic = a.chromatogram(0, &c[0].id).unwrap();
        assert_eq!(tic.time.len(), r.chromatograms[0].time.len(), "{name}");
    }
    // the other examples open without an error (ion mobility frames, a UV trace, an image); the grid encoding is refused with its reason
    for name in [
        "has_uv.mzpeak",
        "diaPASEF.ref.mzpeak",
        "Example_Processed.img.mzpeak",
        "small.numpress.mzpeak",
    ] {
        let mut a = open(name, &std::fs::read(format!("{dir}/{name}")).unwrap())
            .unwrap_or_else(|e| panic!("{name}: {}", e.key));
        for k in 0..a.samples()[0].scansioni {
            a.scan(0, k)
                .unwrap_or_else(|e| panic!("{name} scan {k}: {}", e.key));
        }
    }
    let e = open(
        "diaPASEF.grid.mzpeak",
        &std::fs::read(format!("{dir}/diaPASEF.grid.mzpeak")).unwrap(),
    )
    .err()
    .expect("the grid encoding is not read yet");
    assert_eq!(e.key, "err.file.notThisFormat");
}
