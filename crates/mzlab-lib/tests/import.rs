use mzlab_lib::build::{build_in_memory, BuildOpts, Builder};
use mzlab_lib::import::{Batch, Origin, Report};
use mzlab_lib::parse::{parse_all, Format};
use mzlab_lib::read::{Library, CACHE_BYTES};
use mzlab_lib::search::{flash_scores, FlashMode, Query};
use mzlab_lib::sha256::{hex, sha256};

const MSP: &[u8] = b"Name: Alpha\nPrecursorMZ: 300\nNum Peaks: 2\n80 10\n90 30\n\nName: Missing\nNum Peaks: 1\n90 20\n";
const MGF: &[u8] = b"BEGIN IONS\nTITLE=Beta\nPEPMASS=310\n50 100\n60 70\nEND IONS\n";
const JSON: &[u8] = br#"{"compound_name":"Gamma","precursor_mz":350,"peaks":[[50,10],[60,20]]}"#;

#[test]
fn mixed_inputs_match_independent_indexes_and_keep_diagnostics() {
    let mut batch = Batch::default();
    for (name, data, fmt) in [
        ("a.msp", MSP, Format::Msp),
        ("b.mgf", MGF, Format::Mgf),
        ("c.jsonl", JSON, Format::Json),
    ] {
        let mut out = Vec::new();
        let result = batch
            .add(&format!("folder/{name}"), data, Vec::new(), &mut out)
            .unwrap();
        let (records, stats) = parse_all(fmt, data);
        let digest = hex(&sha256(&[data]));
        let mut reference = Builder::new(Vec::new(), BuildOpts::default());
        reference.set_source(name, "", &digest);
        for record in records {
            reference.add(&record).unwrap();
        }
        let mut expected = Vec::new();
        reference.finish(&mut expected).unwrap();
        assert_eq!(out, expected);
        let lib = Library::open(out.as_slice(), CACHE_BYTES).unwrap();
        lib.verify().unwrap();
        assert!(lib.is_indexed());
        let (mz, it) = lib.peaks(0).unwrap();
        let q = Query::new(lib.rec(0).unwrap().prec, 1, &mz, &it).unwrap();
        let all: Vec<_> = std::iter::once(0..lib.n_spectra()).collect();
        let hits = flash_scores(&lib, &q, FlashMode::Open, 0.02, &all).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].index, 0);
        assert!(hits[0].score > 0.99);
        assert_eq!(lib.info().source, name);
        assert_eq!(lib.info().sha256, digest);
        assert_eq!(stats.dropped, u64::from(fmt == Format::Msp));
        assert_eq!(
            result,
            Report::Imported {
                origin: Origin::Text(fmt, stats),
                spectra: 1,
                digest
            }
        );
    }
}

#[test]
fn only_successful_files_claim_their_digest() {
    let mut batch = Batch::default();
    let mut out = Vec::new();
    for (name, data) in [("unsupported.db", MSP), ("bad.mzlib", &b"MZLB"[..])] {
        assert!(batch.add(name, data, Vec::new(), &mut out).is_err());
        assert!(out.is_empty());
    }
    batch.add("a.msp", MSP, Vec::new(), &mut out).unwrap();
    let mut duplicate = Vec::new();
    assert_eq!(
        batch
            .add("renamed.msp", MSP, Vec::new(), &mut duplicate)
            .unwrap(),
        Report::Duplicate { first: 2 }
    );
    assert!(duplicate.is_empty());
}

#[test]
fn indexed_inputs_are_verified_and_slim_copies_are_completed() {
    let (records, _) = parse_all(Format::Mgf, MGF);
    let (full, _) = build_in_memory(&records, BuildOpts::default()).unwrap();
    let (slim, _) = build_in_memory(
        &records,
        BuildOpts {
            slim: true,
            ..BuildOpts::default()
        },
    )
    .unwrap();
    let mut batch = Batch::default();
    for (data, origin) in [(&slim, Origin::Slim), (&full, Origin::Indexed)] {
        let mut out = Vec::new();
        let result = batch.add("in.mzlib", data, Vec::new(), &mut out).unwrap();
        assert_eq!(out, full);
        assert_eq!(
            result,
            Report::Imported {
                origin,
                spectra: 1,
                digest: hex(&sha256(&[data]))
            }
        );
    }
}

#[test]
fn failed_writes_can_be_retried() {
    struct Fail;
    impl mzlab_lib::io::Sink for Fail {
        fn write_at(&mut self, _: u64, _: &[u8]) -> mzlab_lib::error::Result<()> {
            Err(mzlab_lib::error::Error::new("lib.err.corrupt"))
        }
    }
    let mut batch = Batch::default();
    assert!(batch.add("a.mgf", MGF, Vec::new(), &mut Fail).is_err());
    let report = batch
        .add("a.mgf", MGF, Vec::new(), &mut Vec::new())
        .unwrap();
    assert!(matches!(report, Report::Imported { spectra: 1, .. }));
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    struct Folder(PathBuf);
    impl Folder {
        fn new(case: &str) -> Self {
            let path =
                std::env::temp_dir().join(format!("mzlab-import-{case}-{}", std::process::id()));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn published_archives_match_memory_and_duplicates_leave_no_files() {
        let dir = Folder::new("mixed");
        let mut batch = Batch::default();
        let mut memory = Batch::default();
        for (index, (name, data)) in [("folder/a.msp", MSP), ("b.mgf", MGF), ("other.json", JSON)]
            .into_iter()
            .enumerate()
        {
            let mut expected = Vec::new();
            let report = memory.add(name, data, Vec::new(), &mut expected).unwrap();
            let path = dir.0.join(format!("{index}.mzlib"));
            assert_eq!(batch.publish(name, data, &path).unwrap(), report);
            assert_eq!(fs::read(&path).unwrap(), expected);
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                assert_eq!(fs::metadata(path).unwrap().permissions().mode() & 0o077, 0);
            }
        }
        assert_eq!(
            batch
                .publish("again.mgf", MGF, &dir.0.join("unused.mzlib"))
                .unwrap(),
            Report::Duplicate { first: 1 }
        );
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 3);
    }

    #[test]
    fn publication_failure_preserves_existing_content_and_allows_retry() {
        let dir = Folder::new("retry");
        let existing = dir.0.join("old.mzlib");
        let fresh = dir.0.join("new.mzlib");
        fs::write(&existing, b"original").unwrap();
        let mut batch = Batch::default();
        assert!(batch.publish("broken.mzlib", b"MZLB", &fresh).is_err());
        assert!(batch.publish("a.msp", MSP, &existing).is_err());
        assert_eq!(fs::read(&existing).unwrap(), b"original");
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
        assert!(matches!(
            batch.publish("a.msp", MSP, &fresh).unwrap(),
            Report::Imported { .. }
        ));
        assert_eq!(
            batch.publish("copy.msp", MSP, &existing).unwrap(),
            Report::Duplicate { first: 2 }
        );
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 2);
    }

    #[test]
    fn slim_and_indexed_inputs_publish_identical_searchable_bytes() {
        let dir = Folder::new("indexed");
        let (records, _) = parse_all(Format::Mgf, MGF);
        let (full, _) = build_in_memory(&records, BuildOpts::default()).unwrap();
        let (slim, _) = build_in_memory(
            &records,
            BuildOpts {
                slim: true,
                ..BuildOpts::default()
            },
        )
        .unwrap();
        let mut batch = Batch::default();
        for (filename, data) in [("slim.mzlib", &slim), ("indexed.mzlib", &full)] {
            let path = dir.0.join(filename);
            batch.publish(filename, data, &path).unwrap();
            assert_eq!(fs::read(path).unwrap(), full);
        }
    }

    #[cfg(unix)]
    #[test]
    fn destination_symlink_is_neither_replaced_nor_followed() {
        let dir = Folder::new("link");
        let link = dir.0.join("existing.mzlib");
        let target = dir.0.join("absent");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        let err = Batch::default().publish("a.msp", MSP, &link).unwrap_err();
        assert_eq!(err.key, "lib.err.io");
        assert!(err.params.is_empty());
        assert_eq!(fs::read_link(&link).unwrap(), target);
        assert!(!target.exists());
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
    }
}
