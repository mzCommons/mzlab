#![cfg(feature = "thermo")]
//! The synthetic Orbitrap v66 writer (`examples/thermo_synthetic.rs`, the stand-in for the speed benches of high-resolution `.raw`) gives a file the reader opens:
//! the scan count, the MS1/MS2 cycle, profile MS1 with centroids at the m/z it wrote, MS2 with a precursor. Small file in a temporary folder, removed afterwards.
//! A pinned hash of every decoded scan (centroids and profile) is the gate of any change to the decoder: it must give the same values.
use mzlab_core::mzml::Spectrum;
use mzlab_core::readers::{FileSet, Limits, Losses, Member, EVENTS_REFUSED};
use sha2::{Digest, Sha256};

mod common_thermo_hr;
use common_thermo_hr::{folder, generate};

#[test]
fn the_synthetic_orbitrap_file_opens_with_its_cycle() {
    let d = folder("ciclo");
    let f = d.join("hr.raw");
    generate(
        &f,
        &[
            "--scans",
            "66",
            "--peaks",
            "40",
            "--ms2",
            "10",
            "--ms2-peaks",
            "12",
            "--trailer",
            "30",
            "--seed",
            "7",
        ],
    );
    let b = std::fs::read(&f).unwrap();
    let _ = std::fs::remove_dir_all(&d);
    let set = FileSet {
        members: vec![Member {
            name: "hr.raw".into(),
            dim: b.len() as u64,
            data: Box::new(b),
            sha1: None,
        }],
    };
    let mut l = mzlab_lettori::open(set, &Limits::sito()).expect("open");
    let ix = l.index(0).expect("index").to_vec();
    assert_eq!(ix.len(), 66);
    for (k, v) in ix.iter().enumerate() {
        assert_eq!(v.livello, if k % 11 == 0 { 1 } else { 2 }, "scan {k}");
        assert_eq!(v.polarita, 1);
        assert!(v.filtro.starts_with("FTMS"), "{}", v.filtro);
        assert_eq!(v.precursore.is_some(), v.livello == 2, "scan {k}");
    }
    for k in [0usize, 11, 55] {
        let s = l.scan(0, k).expect("ms1");
        assert_eq!(s.level, 1);
        assert_eq!(s.mz.len(), 40, "the centroid list of the packet");
        assert!(s.mz.windows(2).all(|w| w[0] < w[1]));
        assert!(s.mz.iter().all(|&m| (100.0..=1500.0).contains(&m)));
        let p = l
            .scan_profile(0, k)
            .expect("profile")
            .expect("an MS1 profile");
        assert!(p.mz.len() > s.mz.len());
    }
    let s = l.scan(0, 1).expect("ms2");
    assert_eq!(s.level, 2);
    assert_eq!(s.mz.len(), 12);
    assert!(s.precursor.is_some_and(|p| p > 150.0));
}

/// TH-15: a sound v66 file whose header says an unverified number its layout does not fit is refused with that number (60 and 62 are verified versions: their own layouts are not a "guess").
#[test]
fn a_v66_file_relabelled_with_an_unverified_version_is_refused_with_its_number() {
    let d = folder("versione");
    let f = d.join("hr.raw");
    generate(&f, &["--scans", "12", "--seed", "3"]);
    let b = std::fs::read(&f).unwrap();
    let _ = std::fs::remove_dir_all(&d);
    // the version is the u32 after the magic (2 bytes), the signature (18) and four reserved u32
    assert_eq!(b[36..40], 66u32.to_le_bytes());
    for v in [8u32, 47, 65] {
        let mut x = b.clone();
        x[36..40].copy_from_slice(&v.to_le_bytes());
        let set = FileSet {
            members: vec![Member {
                name: "hr.raw".into(),
                dim: x.len() as u64,
                data: Box::new(x),
                sha1: None,
            }],
        };
        match mzlab_lettori::open(set, &Limits::sito()) {
            Ok(_) => panic!("v{v} opened"),
            Err(e) => {
                assert_eq!(e.key, "err.file.rawVersion", "v{v}");
                assert!(
                    e.params
                        .iter()
                        .any(|(k, val)| *k == "version" && *val == v.to_string()),
                    "v{v}: {:?}",
                    e.params
                );
            }
        }
    }
}

/// TH-15: a sound v66 file labelled with a number above the verified ones opens with the v66 layout.
#[test]
fn a_v66_file_labelled_above_the_verified_versions_opens_with_the_nearest_layout() {
    let d = folder("versione_alta");
    let f = d.join("hr.raw");
    generate(&f, &["--scans", "12", "--seed", "3"]);
    let b = std::fs::read(&f).unwrap();
    let _ = std::fs::remove_dir_all(&d);
    for v in [67u32, 70, 100] {
        let mut x = b.clone();
        x[36..40].copy_from_slice(&v.to_le_bytes());
        let set = FileSet {
            members: vec![Member {
                name: "hr.raw".into(),
                dim: x.len() as u64,
                data: Box::new(x),
                sha1: None,
            }],
        };
        assert!(mzlab_lettori::open(set, &Limits::sito()).is_ok(), "v{v}");
    }
}

/// A v66 file whose scan-event table no layout walks is refused by name (TH-01); its scans then have no event, so their MS level is unknown (0), not MS1.
#[test]
fn scans_without_a_readable_event_have_no_ms_level() {
    let d = folder("senza_eventi");
    let f = d.join("hr.raw");
    generate(&f, &["--scans", "12", "--seed", "5"]);
    let mut b = std::fs::read(&f).unwrap();
    let _ = std::fs::remove_dir_all(&d);
    let raw = opentfraw::RawFileReader::open(std::io::Cursor::new(b.clone())).expect("open");
    assert!(raw.warnings.is_empty(), "{:?}", raw.warnings);
    // 12 events of 288 bytes declared as 11 (v66: `ntrailer` of the run header, 72 bytes before its 64-bit trailer address): no layout of 11 events fills them
    let rh = raw.run_header.own_addr as usize;
    let trailer = raw.run_header.scan_trailer_addr.to_le_bytes();
    let at = rh + b[rh..].windows(8).position(|w| w == trailer).unwrap() - 72;
    assert_eq!(b[at..at + 4], 12u32.to_le_bytes());
    b[at..at + 4].copy_from_slice(&11u32.to_le_bytes());
    let raw = opentfraw::RawFileReader::open(std::io::Cursor::new(b.clone())).expect("open");
    assert!(
        raw.warnings.iter().any(|w| matches!(
            w,
            opentfraw::Warning::Skipped {
                stage: "ScanEvents",
                ..
            }
        )),
        "{:?}",
        raw.warnings
    );
    let m = opentfraw::mzml::scan_metadata(&raw, &mut std::io::Cursor::new(b.clone()), 0).unwrap();
    assert_eq!(m.ms_level, None);
    let set = FileSet {
        members: vec![Member {
            name: "hr.raw".into(),
            dim: b.len() as u64,
            data: Box::new(b),
            sha1: None,
        }],
    };
    let mut l = mzlab_lettori::open(set, &Limits::sito()).expect("open");
    let ix = l.index(0).expect("index").to_vec();
    assert_eq!(ix.len(), 12);
    assert!(
        ix.iter().all(|e| e.livello == 0),
        "{:?}",
        ix.iter().map(|e| e.livello).collect::<Vec<_>>()
    );
    assert_eq!(l.scan(0, 0).expect("scan").level, 0);
    // every scan is read, none with its event: the losses say so with their own cause, not as a cut file
    assert_eq!(
        l.losses(0).expect("losses"),
        Losses::of(12, 0, EVENTS_REFUSED)
    );
}

#[test]
fn the_same_seed_writes_the_same_bytes() {
    let d = folder("seme");
    let (a, b) = (d.join("a.raw"), d.join("b.raw"));
    for f in [&a, &b] {
        generate(
            f,
            &[
                "--scans", "24", "--peaks", "30", "--ms2", "3", "--seed", "3",
            ],
        );
    }
    let (x, y) = (std::fs::read(&a).unwrap(), std::fs::read(&b).unwrap());
    let _ = std::fs::remove_dir_all(&d);
    assert_eq!(x, y);
}

fn fold(h: &mut Sha256, s: &Spectrum) {
    h.update((s.mz.len() as u64).to_le_bytes());
    s.mz.iter().for_each(|m| h.update(m.to_le_bytes()));
    s.intensity.iter().for_each(|y| h.update(y.to_le_bytes()));
    if let Some(w) = &s.wide {
        w.iter().for_each(|y| h.update(y.to_le_bytes()));
    }
    h.update([s.level]);
    h.update(s.rt.to_le_bytes());
    h.update(s.precursor.unwrap_or(-1.0).to_le_bytes());
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

#[test]
fn the_decoded_scans_of_a_profile_file_keep_their_pinned_hash() {
    let d = folder("impronta");
    let f = d.join("p.raw");
    let args = [
        "--scans", "120", "--peaks", "300", "--bins", "16", "--ms2", "5", "--seed", "11",
    ];
    generate(&f, &args);
    let b = std::fs::read(&f).unwrap();
    let _ = std::fs::remove_dir_all(&d);
    let file = hex(&Sha256::digest(&b));
    let set = FileSet {
        members: vec![Member {
            name: "p.raw".into(),
            dim: b.len() as u64,
            data: Box::new(b),
            sha1: None,
        }],
    };
    let mut l = mzlab_lettori::open(set, &Limits::sito()).expect("open");
    let n = l.index(0).expect("index").len();
    let mut h = Sha256::new();
    for k in 0..n {
        fold(&mut h, &l.scan(0, k).expect("scan"));
        if let Some(p) = l.scan_profile(0, k).expect("profile") {
            fold(&mut h, &p);
        }
    }
    let got = hex(&h.finalize());
    // the method document: the trailer passes (the field ranges and the series) are in it
    // the crate version is in it: held as a placeholder so a release does not break the pin
    let text = l
        .method(0)
        .expect("method")
        .replace(env!("CARGO_PKG_VERSION"), "@VERSION@");
    let method = hex(&Sha256::digest(text.as_bytes()));
    eprintln!("file {file} decoded {got} method {method}");
    assert_eq!(method, METHOD_SHA256, "the method document changed");
    assert_eq!(
        file, FILE_SHA256,
        "the writer changed: a new pin needs a new reason"
    );
    assert_eq!(got, DECODED_SHA256, "the decoder gives other values");
}

// #5895: the writer follows the layout of instrument files, block by block (`tools/raw_layout_check.py`). The method document changed with it: the header
// has dates and names, the run its own instrument strings and its logs. The decoded scans keep their pin.
const FILE_SHA256: &str = "fcc46eb71cf1f998be5c381f085d64d6123a09edbd1e60347a65e64c4905c8ff";
const METHOD_SHA256: &str = "f9904fa906a93f20e5cb346cbaba53573a2276a5bb069ce5db2641cc3001a6e6";
// Centroid MS2 scans return Ok(None) from scan_profile instead of duplicating their centroid peaks.
const DECODED_SHA256: &str = "832e7c10761fa6ecd4e8013e870d4d3b5a72e899b75170bf08f756bd53c42103";

#[test]
fn the_metadata_from_the_known_trailer_fields_is_the_metadata_from_the_whole_record() {
    // `scan_metadata` (the index at open) decodes only the trailer fields `ScanParams` reads: every scan must come out as from the whole record
    let d = folder("campi");
    let f = d.join("hr.raw");
    generate(
        &f,
        &[
            "--scans", "44", "--peaks", "20", "--ms2", "10", "--seed", "3",
        ],
    );
    let b = std::fs::read(&f).unwrap();
    let _ = std::fs::remove_dir_all(&d);
    let mut c = std::io::Cursor::new(b);
    let raw = opentfraw::RawFileReader::open(&mut c).expect("open");
    let first = raw.run_header.sample_info.first_scan_number;
    for k in 0..raw.num_scans {
        let whole = raw.scan_params(&mut c, first + k).expect("trailer");
        let known = raw.scan_params_known(&mut c, first + k).expect("trailer");
        assert!(known.record().values.len() < whole.record().values.len());
        let a = opentfraw::mzml::scan_metadata_with(&raw, k, Some(whole));
        let b = opentfraw::mzml::scan_metadata(&raw, &mut c, k);
        assert_eq!(format!("{a:?}"), format!("{b:?}"), "scan {k}");
        assert!(b.is_some_and(|m| k % 11 == 0 || m.precursor.is_some()));
    }
}

/// `/api/dda_window` of a DDA `.raw` written with `args`, for the queries `qs(last RT, scans)`: (page, app and CLI, index alone) per query. The page reads
/// the index and source of the mzML the reader writes, the app and CLI those of the reader.
fn dda_windows(
    name: &str,
    args: &[&str],
    qs: impl Fn(f64, &[mzlab_core::idxread::Scan]) -> Vec<String>,
) -> Vec<(String, String, String)> {
    use mzlab_core::idxread::Index;
    use mzlab_core::routes::{Query, Routes};
    use mzlab_core::source::ReaderSource;
    use mzlab_core::{mzidx, readers_mzml, upload};
    let d = folder(name);
    let f = d.join("dda.raw");
    generate(&f, args);
    let b = std::fs::read(&f).unwrap();
    let _ = std::fs::remove_dir_all(&d);
    let mut set = FileSet {
        members: vec![Member {
            name: "dda.raw".into(),
            dim: b.len() as u64,
            data: Box::new(b),
            sha1: None,
        }],
    };
    let members = upload::impronte(&mut set).unwrap();
    let mut l = mzlab_lettori::open(set, &Limits::desktop()).expect("open");
    let mzml = readers_mzml::write(&mut *l, 0, Vec::new(), &mut |_, _| {}).unwrap();
    let pa = upload::prepare(&mut mzml.clone(), mzml.len() as u64, "dda.mzML").unwrap();
    let (ia, _) = mzidx::build_mzml_to_vec(&pa.table, &mzml, mzidx::DEFAULT_BUDGET).unwrap();
    let pb = upload::prepare_reader(&mut *l, 0, &members, "dda.mzML").unwrap();
    let mut ib = std::io::Cursor::new(Vec::new());
    mzidx::build_reader(&pb.table, &mut *l, 0, &mut ib, mzidx::DEFAULT_BUDGET).unwrap();
    let ib = ib.into_inner();
    let mut ra = Routes::new(Index::open(ia.clone(), ia.len() as u64).unwrap());
    let mut rb = Routes::new(Index::open(ib.clone(), ib.len() as u64).unwrap());
    let hi = ra.idx.scans.iter().map(|s| s.rt).fold(0.0, f64::max);
    qs(hi, &ra.idx.scans.clone())
        .iter()
        .map(|q| {
            let q = Query::parse(q);
            let a = ra
                .mzml_route("/api/dda_window", &q, &mut mzml.clone())
                .unwrap()
                .unwrap();
            let c = rb
                .mzml_route(
                    "/api/dda_window",
                    &q,
                    &mut ReaderSource { l: &mut *l, c: 0 },
                )
                .unwrap()
                .unwrap();
            let plain = ra.handle("/api/dda_window", &q).unwrap().unwrap();
            (a, c, plain)
        })
        .collect()
}

/// A `.raw` reader gives the precursor intensity of every MS2 (`MS:1000042`, the parent survey scan summed within 1.5 m/z), so the page (the index and
/// source of the mzML the reader writes) and the app and CLI (the reader's own) give the same bytes with nothing left to fill: no null, no cut, at any
/// size of the run, for the window and for one precursor. The filling past a number of parents (`pintCut`) is tested on `filled` itself.
#[test]
fn the_dda_window_of_a_raw_has_its_precursor_intensities_from_the_reader() {
    let args = [
        "--scans", "830", "--peaks", "20", "--ms2", "1", "--seed", "11", "--dda",
    ];
    let qs = |hi: f64, scans: &[mzlab_core::idxread::Scan]| {
        let m = scans
            .iter()
            .find_map(|s| s.precursor.filter(|_| s.level > 1))
            .unwrap();
        vec![
            format!("r0=0&r1={hi}"),
            format!("r0=0&r1={}", hi / 4.0),
            format!("r0=0&r1={hi}&parents=10"),
            format!("r0=0&r1={hi}&mz={m}"),
            format!("r0=0&r1={hi}&mz=1e9"),
        ]
    };
    let r = dda_windows("ddaw", &args, qs);
    for (a, c, plain) in &r[..4] {
        assert_eq!(a, c);
        assert!(!a.contains("pintCut") && !a.contains("null"), "{a}");
        assert!(
            !plain.contains("pintCut") && !plain.contains("null"),
            "{plain}"
        );
    }
    assert_eq!(r[3].0.matches("\"prec\"").count(), 1, "{}", r[3].0);
    assert!(r[4].0.ends_with(r#""groups":[]}"#), "{}", r[4].0);
}
