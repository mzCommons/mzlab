#![cfg(feature = "thermo")]
//! The flat runs of a GC-MS single quadrupole (ISQ): full scans of level 1, never the SRM of a triple quadrupole, whose files share the layout; and
//! the model named by the instrument's own strings (InstID). Invented numbers.

use mzlab_core::readers::{self, FileSet, Limits, Member};
use mzlab_rawsynth::checksum::{seal, Checksum};
use mzlab_rawsynth::tsq::Raw;

/// A flat run whose InstID block (after the run header, the end of the file) names `model`.
fn run(model: &str) -> Vec<u8> {
    let mut b = Raw::tsq(57, 6).bytes();
    b.extend([0u8; 12]);
    for text in [model, model, "", "", "", "", "", "", ""] {
        b.extend((text.encode_utf16().count() as u32).to_le_bytes());
        b.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    }
    seal(&mut b, Checksum::Right);
    b
}

fn set(bytes: &[u8]) -> FileSet {
    FileSet {
        members: vec![Member {
            name: "run.raw".into(),
            dim: bytes.len() as u64,
            data: Box::new(bytes.to_vec()),
            sha1: None,
        }],
    }
}

fn levels(bytes: &[u8]) -> Vec<u8> {
    let mut r = readers::open(set(bytes), &Limits::sito()).expect("opens");
    let index = r.index(0).expect("index");
    index.iter().map(|s| s.livello).collect()
}

#[test]
fn an_isq_run_is_full_scans_and_a_tsq_run_transitions() {
    assert_eq!(levels(&run("ISQ")), [1; 6]);
    assert_eq!(levels(&run("ISQ LT")), [1; 6]);
    assert_eq!(levels(&run("TSQ Vantage")), [2; 6]);
    // no name at all: an old flat run stays a transition run
    assert_eq!(levels(&run("")), [2; 6]);
}

#[test]
fn the_model_is_the_one_the_instrument_writes_of_itself() {
    let model = |name: &str| {
        let r = opentfraw::RawFileReader::open(std::io::Cursor::new(run(name))).expect("opens");
        r.instrument_model
    };
    assert_eq!(model("ISQ"), Some("ISQ"));
    assert_eq!(model("LTQ FT"), Some("LTQ FT"));
    assert_eq!(model("Orbitrap IQ-X"), Some("Orbitrap IQ-X"));
    assert_eq!(
        model("TSQ Quantum Access Max"),
        Some("TSQ Quantum Access MAX")
    );
    assert_eq!(model("Another instrument"), None);
}

#[test]
fn the_early_tic_is_the_one_of_the_index() {
    for name in ["ISQ", "TSQ Vantage"] {
        let b = run(name);
        let mut r = readers::open(set(&b), &Limits::sito()).expect("opens");
        let whole = mzlab_core::readers::tic_ms1(r.index(0).expect("index"));
        let early = mzlab_core::rawreader::early_tic(&mut set(&b)).expect("early");
        assert_eq!(early, whole, "{name}");
    }
}

/// The scan filters of these instruments name no analyzer: the header takes it from the model, and the scans say what read them.
#[test]
fn the_header_names_the_analyzer_of_the_model() {
    let header = |name: &str| {
        let mut r = readers::open(set(&run(name)), &Limits::sito()).expect("opens");
        let h = r.mzml_header(0).expect("header").expect("a header");
        assert!(h.configs.is_empty(), "{name}: one configuration");
        h.components
            .iter()
            .filter(|c| c.0 != "source")
            .map(|c| c.2.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(header("ISQ"), ["quadrupole", "electron multiplier"]);
    assert_eq!(
        header("TSQ Vantage"),
        [
            "quadrupole",
            "quadrupole",
            "quadrupole",
            "electron multiplier"
        ]
    );
    assert_eq!(
        header("LCQ Deca"),
        ["quadrupole ion trap", "electron multiplier"]
    );
    // no name: nothing is made up
    assert!(header("").iter().all(|c| !c.contains("ion trap")));
}

/// A model the vocabulary has no term for is written as the generic term with its name in a `userParam`, and read back as that name.
#[test]
fn a_model_without_a_term_keeps_its_name_in_the_mzml() {
    let written = |name: &str| {
        let mut r = readers::open(set(&run(name)), &Limits::sito()).expect("opens");
        let mut mz = Vec::new();
        mzlab_core::readers_mzml::write(&mut *r, 0, &mut mz, &mut |_, _| {}).expect("mzML");
        String::from_utf8(mz).expect("text")
    };
    const GENERIC: &str = "accession=\"MS:1000483\"";
    for name in ["LCQ Deca XP", "LCQ DUO", "TSQ Quantum Discovery"] {
        let text = written(name);
        assert!(text.contains(GENERIC), "{name}");
        assert!(
            text.contains(&format!(
                "<userParam name=\"instrument model\" value=\"{name}\"/>"
            )),
            "{name}"
        );
        let size = text.len() as u64;
        let meta = mzlab_core::mzmlhead::Mzml::new(text.into_bytes(), size)
            .metadata()
            .expect("metadata");
        assert_eq!(meta.instrument, name);
    }
    // a model with its own term needs no text, a file that names none has none
    for name in ["ISQ", "Another instrument"] {
        assert!(
            !written(name).contains("name=\"instrument model\""),
            "{name}"
        );
    }
}
