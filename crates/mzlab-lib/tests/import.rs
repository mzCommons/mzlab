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
