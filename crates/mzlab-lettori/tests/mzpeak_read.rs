//! The module `aperti` reads mzPeak 0.9 (docs/agenti/readers-mzpeak.md). The archives in `tests/data/mzpeak` come from pyarrow (`tests/mzpeak_fixtures.py`, values by formula):
//! the point layout with null marking, the chunk layout (delta and basic encodings), an unpacked folder, an archive of a version this reader was not written for, the ion mobility of each point and auxiliary arrays.
//! The official examples of the format are in the private data repository (`MZLAB_DATI`), or in the folder that `MZPEAK_EXAMPLES` names; their tests are skipped without them.
#![cfg(feature = "mzpeak")]

mod common;
#[path = "../../../tools/dati_percorsi.rs"]
mod dati_percorsi;

use common::{file_set, written_mzml};
use mzlab_core::error::Result;
use mzlab_core::readers::{FileSet, Limits, Losses, Member, Reader, CHECKSUM, MEMBER_MISSING};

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

const GRID: &[u8] = include_bytes!("data/mzpeak/synth_grid.mzpeak");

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
fn the_grid_encoding_gives_the_same_spectra() {
    check(&mut *open("run.mzpeak", GRID).unwrap(), "grid");
}

#[test]
fn an_unknown_grid_model_is_an_error_that_names_it() {
    // the model of the first chunk becomes one that nobody has defined
    let mut b = GRID.to_vec();
    let at: Vec<usize> = (0..b.len() - 10)
        .filter(|i| &b[*i..*i + 10] == b"MS:1003824")
        .collect();
    assert!(!at.is_empty());
    for i in at {
        b[i..i + 10].copy_from_slice(b"MS:1003829");
    }
    let mut l = open("run.mzpeak", &b).unwrap();
    let e = l.scan(0, 0).expect_err("an unknown grid model");
    assert!(format!("{e:?}").contains("MS:1003829"), "{e:?}");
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

/// The files of the unpacked archive, without the ones named.
fn unpacked_without(gone: &[&str]) -> FileSet {
    let dir =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/mzpeak/synth_unpacked");
    let mut members = Vec::new();
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        let name = p.file_name().unwrap().to_string_lossy().into_owned();
        if !gone.contains(&name.as_str()) {
            let b = std::fs::read(&p).unwrap();
            members.push(Member {
                name: format!("run/{name}"),
                dim: b.len() as u64,
                data: Box::new(b),
                sha1: None,
            });
        }
    }
    FileSet { members }
}

#[test]
fn a_missing_table_is_counted_and_named_never_an_empty_read() {
    let gone = "spectra_metadata.parquet";
    let mut l = mzlab_lettori::open(unpacked_without(&[gone]), &Limits::sito()).unwrap();
    let lost = l.losses(0).unwrap();
    assert_eq!((lost.declared, lost.read, lost.members), (4, 0, 1));
    assert_eq!(lost.cause, MEMBER_MISSING);
    // the chromatograms are still there
    assert_eq!(l.chromatogram(0, "TIC").unwrap().time.len(), 4);
    let out = String::from_utf8(written_mzml(&mut l)).unwrap();
    assert!(out.contains("mzPeak note") && out.contains(gone));

    // the times of the scans are gone, the scans are not: still a partial read
    let gone = "spectra_metadata_scans.parquet";
    let mut l = mzlab_lettori::open(unpacked_without(&[gone]), &Limits::sito()).unwrap();
    let lost = l.losses(0).unwrap();
    assert_eq!((lost.declared, lost.read, lost.members), (4, 4, 1));
    assert!(lost.partial() && lost.cause == MEMBER_MISSING);

    let mut whole = mzlab_lettori::open(unpacked_without(&[]), &Limits::sito()).unwrap();
    assert_eq!(whole.losses(0).unwrap(), Losses::complete(4));
}

#[test]
fn a_changed_byte_in_any_member_fails_its_checksum() {
    for src in [POINT, CHUNKED, GRID, ZSTD] {
        let whole = open("run.mzpeak", src).unwrap().losses(0).unwrap();
        assert_eq!(whole, Losses::complete(4));
        let entries = mzlab_core::zipread::list(&mut src.to_vec(), src.len() as u64).unwrap();
        for e in entries {
            // the middle of the member, past its local header
            let at = (e.offset + 30 + e.name.len() as u64 + e.size / 2) as usize;
            let mut b = src.to_vec();
            b[at] ^= 0x10;
            // a member that no longer opens may leave nothing to read: an error is fine too
            let Ok(mut l) = open("run.mzpeak", &b) else {
                continue;
            };
            let lost = l.losses(0).unwrap();
            assert_eq!((lost.members, lost.cause), (1, CHECKSUM), "{}", e.name);
            assert!(lost.partial(), "{}", e.name);
        }
    }
}

#[test]
fn a_damaged_table_of_the_scans_leaves_the_rest_open() {
    let e = mzlab_core::zipread::list(&mut POINT.to_vec(), POINT.len() as u64).unwrap();
    let e = e
        .iter()
        .find(|e| e.name.ends_with("spectra_metadata.parquet") && !e.name.contains("wave"))
        .unwrap();
    let from = e.offset as usize + 30 + e.name.len();
    let mut b = POINT.to_vec();
    b[from..from + e.size as usize].fill(0);
    let mut l = open("run.mzpeak", &b).unwrap();
    let lost = l.losses(0).unwrap();
    assert_eq!((lost.declared, lost.read, lost.members), (4, 0, 1));
    assert_eq!(lost.cause, CHECKSUM);
    let out = String::from_utf8(written_mzml(&mut l)).unwrap();
    assert!(out.contains("do not match their checksum") && out.contains(&e.name));
}

/// The mzML written from the archive `b`.
fn written_text(b: &[u8]) -> String {
    String::from_utf8(written_mzml(&mut open("run.mzpeak", b).unwrap())).unwrap()
}

const MOBILITY: &[u8] = include_bytes!("data/mzpeak/synth_mobility.mzpeak");
const AUX: &[u8] = include_bytes!("data/mzpeak/synth_aux.mzpeak");

#[test]
fn the_mobility_of_each_point_is_kept_and_the_spectrum_shown_is_the_sum() {
    let mut l = open("run.mzpeak", MOBILITY).unwrap();
    let s = l.scan(0, 1).unwrap();
    assert_eq!(s.mz, [150.25, 250.5, 350.75]);
    assert_eq!(s.intensity, [100.0, 300.0, 200.0]);
    let f = l.scan_extra(0, 1, &s).frame.unwrap();
    assert_eq!(f.mz, [150.25, 250.5, 250.5, 350.75]);
    assert_eq!(f.intensity, vec![100.0, 200.0, 100.0, 200.0].into());
    assert_eq!(f.mobility, vec![1.5, 2.0, 2.5, 3.0].into());
    assert_eq!((f.term().0, f.unit()), ("MS:1002477", "ms"));
    // the points in the order of the ramp come out by m/z
    let s = l.scan(0, 2).unwrap();
    assert_eq!(s.mz, [120.5, 220.5, 320.5, 420.5]);
    assert_eq!(s.intensity, [5.0, 50.0, 25.0, 10.0]);
    let f = l.scan_extra(0, 2, &s).frame.unwrap();
    assert_eq!(f.mz, [120.5, 220.5, 220.5, 320.5, 420.5]);
    assert_eq!(f.intensity, vec![5.0, 20.0, 30.0, 25.0, 10.0].into());
    assert_eq!(f.mobility, vec![1.5, 1.0, 2.0, 1.5, 1.0].into());
    // a profile without a mobility for each point has no frame
    let s = l.scan(0, 3).unwrap();
    assert_eq!(l.scan_extra(0, 3, &s).frame, None);
}

#[test]
fn the_mzml_written_has_the_mobility_of_points_and_scans() {
    let x = written_text(MOBILITY);
    let drift = "accession=\"MS:1002477\" name=\"mean ion mobility drift time array\" value=\"\" unitCvRef=\"UO\" unitAccession=\"UO:0000028\"";
    assert_eq!(x.matches(drift).count(), 2, "{x}");
    // the one of the selected ion is that of its scan: it is written once
    assert_eq!(x.matches("MS:1002476").count(), 2, "{x}");
    for v in ["2.25", "4.5"] {
        let term = format!("accession=\"MS:1002476\" name=\"ion mobility drift time\" value=\"{v}\" unitCvRef=\"UO\" unitAccession=\"UO:0000028\"");
        assert_eq!(x.matches(&term).count(), 1, "{v}: {x}");
    }
}

#[test]
fn auxiliary_arrays_are_read_beside_the_peaks_and_in_place_of_them() {
    let mut l = open("run.mzpeak", AUX).unwrap();
    check(&mut *l, "auxiliary");
    let s = l.scan(0, 1).unwrap();
    let extra = l.scan_extra(0, 1, &s).arrays;
    let got: Vec<_> = extra
        .iter()
        .map(|a| (&*a.cv, &*a.name, &a.values[..]))
        .collect();
    let want: [(&str, &str, &[f64]); 4] = [
        ("MS:1000516", "charge array", &[1.0, 2.0, 1.0]),
        ("MS:1000517", "signal to noise array", &[8.5, 32.0, 16.25]),
        ("MS:1000786", "baseline", &[0.5, 0.25, 0.125]),
        ("MS:1000786", "mass array", &[149.25, 249.5, 349.75]),
    ];
    assert_eq!(got, want);
    let pump = l.chromatogram(0, "pump").unwrap();
    assert_eq!(pump.time, [0.0, 0.5, 1.0]);
    assert_eq!(pump.intensity, [100.0, 150.0, 125.0]);
}

#[test]
fn auxiliary_arrays_that_cannot_stand_beside_the_peaks_are_named_in_the_note() {
    let x = written_text(AUX);
    let note = "auxiliary arrays not read: flow rate array (not one value for each point), comments (not numbers), intensity array (a second array of its kind)";
    assert!(x.contains(note), "{x}");
    assert!(x.contains("name=\"non-standard data array\" value=\"baseline\""));
    let whole = written_text(POINT);
    assert!(!whole.contains("mzPeak note"));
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
    std::thread::scope(|t| {
        for src in [POINT, CHUNKED, GRID, MOBILITY, AUX] {
            t.spawn(move || {
                for at in (0..src.len()).step_by(19) {
                    let mut b = src.to_vec();
                    b[at] ^= 0xFF;
                    if let Ok(mut l) = open("run.mzpeak", &b) {
                        for k in 0..l.samples()[0].scansioni {
                            let _ = l.scan(0, k);
                        }
                    }
                }
            });
        }
    });
}

/// The folder of the official examples, if there is one.
fn examples() -> Option<std::path::PathBuf> {
    let dir = std::env::var_os("MZPEAK_EXAMPLES")
        .map(Into::into)
        .or_else(|| dati_percorsi::path("dati/formati/aperti/mzPeak_ufficiali_psi"));
    if dir.is_none() {
        eprintln!("SKIP mzpeak_read: no official examples (MZLAB_DATI or MZPEAK_EXAMPLES)");
    }
    dir
}

fn official(dir: &std::path::Path, name: &str) -> Box<dyn Reader> {
    let b = std::fs::read(dir.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
    open(name, &b).unwrap_or_else(|e| panic!("{name}: {}", e.key))
}

/// An official example against the mzML of the same run (`small.mzML`).
fn matches_its_mzml(name: &str) {
    let Some(dir) = examples() else { return };
    let r = mzlab_core::mzml::read(std::io::BufReader::new(
        std::fs::File::open(dir.join("small.mzML")).unwrap(),
    ))
    .unwrap();
    let mut a = official(&dir, name);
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
            xn.iter()
                .zip(&yn)
                .all(|(p, q)| (p.0 - q.0).abs() < 1e-6
                    && (p.1 - q.1).abs() <= 1e-3 * q.1.abs() + 1e-3),
            "{name} scan {k}"
        );
    }
    let c = a.chromatograms(0).unwrap();
    let tic = a.chromatogram(0, &c[0].id).unwrap();
    assert_eq!(tic.time.len(), r.chromatograms[0].time.len(), "{name}");
}

#[test]
fn the_official_point_example_matches_its_mzml() {
    matches_its_mzml("small.mzpeak");
}

#[test]
fn the_official_chunked_example_matches_its_mzml() {
    matches_its_mzml("small.chunked.mzpeak");
}

/// A numpress run, a UV trace, an image.
#[test]
fn the_other_official_examples_open_without_an_error() {
    let Some(dir) = examples() else { return };
    for name in [
        "has_uv.mzpeak",
        "Example_Processed.img.mzpeak",
        "small.numpress.mzpeak",
    ] {
        let mut a = official(&dir, name);
        for k in 0..a.samples()[0].scansioni {
            a.scan(0, k)
                .unwrap_or_else(|e| panic!("{name} scan {k}: {}", e.key));
        }
    }
}

/// The same run with its coordinates on the grid and as plain doubles.
#[test]
fn the_official_grid_example_matches_its_plain_twin() {
    let Some(dir) = examples() else { return };
    let mut a = official(&dir, "diaPASEF.grid.mzpeak");
    let mut b = official(&dir, "diaPASEF.ref.mzpeak");
    assert_eq!(a.samples()[0].scansioni, b.samples()[0].scansioni);
    for k in 0..b.samples()[0].scansioni {
        let (x, y) = (a.scan(0, k).unwrap(), b.scan(0, k).unwrap());
        assert!(!y.mz.is_empty(), "diaPASEF scan {k}");
        assert!(close(&x.mz, &y.mz), "diaPASEF scan {k}");
        assert_eq!(x.intensity, y.intensity, "diaPASEF scan {k}");
        let (f, g) = (a.scan_extra(0, k, &x).frame, b.scan_extra(0, k, &y).frame);
        let (f, g) = (f.unwrap(), g.unwrap());
        assert_eq!((f.term().0, f.unit()), ("MS:1003006", "k0"));
        assert!(f.mz.len() >= x.mz.len() && close(&f.mz, &g.mz), "{k}");
        assert_eq!((f.mobility, f.intensity), (g.mobility, g.intensity), "{k}");
    }
}
