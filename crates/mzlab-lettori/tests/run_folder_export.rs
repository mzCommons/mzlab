#![cfg(feature = "tutte")]
//! A run folder with a converted copy inside (`analysis.mzXML` beside `analysis.baf`, as the export of Bruker writes it): the run is read, never the copy. A folder with
//! a copy and no data of a run is read by the copy, as before. Invented numbers only.

#[path = "../../mzlab-core/tests/agilent_synth/mod.rs"]
mod agilent_synth;
mod common_baf;
mod common_ftms;
mod common_sqlite;
mod common_waters;
mod common_xms;
mod common_yep;

use mzlab_core::readers::{FileSet, Limits, Member};

type Files = Vec<(String, Vec<u8>)>;

/// The copies a converter leaves, each with the reader that takes it: its head is what the reader is known by.
fn copies() -> Vec<(&'static str, &'static str, Vec<u8>)> {
    let numpress = "<mzML><spectrum><cvParam accession=\"MS:1002312\"/></spectrum></mzML>";
    vec![
        ("mzxml", "analysis.mzXML", b"<mzXML><msRun/></mzXML>".into()),
        ("mzml-numpress", "analysis.mzML", numpress.into()),
        (
            "mzdata",
            "analysis.mzData",
            b"<mzData version=\"1.05\"/>".into(),
        ),
        ("andi-ms", "run.cdf", b"CDF\x01 mass_values".into()),
    ]
}

/// The runs, each under the reader of its maker.
fn runs() -> Vec<(&'static str, Files)> {
    use common_baf::*;
    let mut s = Spec::new(POSITIVE_MS1, 1000);
    s.profile = Some((samples(&[(1100, 8000)]), Coding::Zlib));
    let (scan, peak) = agilent_synth::encode(&agilent_synth::sample());
    let (tdf, bin) = common_sqlite::pasef::folder(2, 3, 3);
    let waters = common_waters::folder_file();
    let named = |(n, b)| (format!("X.raw/{n}"), b);
    vec![
        (
            "bruker-baf",
            vec![("x.d/analysis.baf".into(), Run::new(vec![s]).bytes())],
        ),
        (
            "bruker-yep",
            common_yep::members("x.d", common_yep::file(&common_yep::run())),
        ),
        (
            "bruker-tdf",
            vec![
                ("x.d/analysis.tdf".into(), tdf),
                ("x.d/analysis.tdf_bin".into(), bin),
            ],
        ),
        (
            "agilent-d",
            vec![
                ("x.D/AcqData/MSScan.bin".into(), scan),
                ("x.D/AcqData/MSPeak.bin".into(), peak),
            ],
        ),
        ("bruker-ftms", common_ftms::folder("x.d", 2)),
        ("waters-raw", waters.into_iter().map(named).collect()),
        (
            "varian-xms",
            vec![("x.d/run.xms".into(), common_xms::full().bytes())],
        ),
    ]
}

fn set(files: &Files) -> FileSet {
    let member = |(name, b): &(String, Vec<u8>)| Member {
        name: name.clone(),
        dim: b.len() as u64,
        data: Box::new(b.clone()),
        sha1: None,
    };
    FileSet {
        members: files.iter().map(member).collect(),
    }
}

fn reader(files: &Files) -> &'static str {
    mzlab_lettori::riconosci(&mut set(files)).map_or("none", |v| v.id)
}

#[test]
fn the_run_is_read_and_not_its_copy() {
    for (maker, files) in runs() {
        assert_eq!(reader(&files), maker);
        let dir = files[0].0.split('/').next().unwrap().to_string();
        let scans = |f: &Files| {
            let mut l = mzlab_lettori::open(set(f), &Limits::desktop()).unwrap();
            l.index(0).unwrap().len()
        };
        let n = scans(&files);
        for (_, name, bytes) in copies() {
            // before the files of the run and after them: a listing can give either
            for at in [0, files.len()] {
                let mut with = files.clone();
                with.insert(at, (format!("{dir}/{name}"), bytes.clone()));
                assert_eq!(reader(&with), maker, "{name}");
                assert_eq!(scans(&with), n, "{maker} with {name}");
            }
        }
    }
}

#[test]
fn a_copy_without_the_data_of_a_run_is_read() {
    for (open, name, bytes) in copies() {
        let copy = (format!("x.d/{name}"), bytes);
        let beside = |n: &str| vec![copy.clone(), (n.to_string(), Vec::new())];
        assert_eq!(reader(&vec![copy.clone()]), open);
        // the methods stay when the data are lost, and a data file can be left empty
        assert_eq!(reader(&beside("x.d/1.m/apexAcquisition.method")), open);
        assert_eq!(reader(&beside("x.d/analysis.baf")), open);
        // the signal of an FT-ICR run needs its method
        let signal = ("x.d/ser".to_string(), vec![1; 64]);
        assert_eq!(reader(&vec![copy.clone(), signal]), open);
    }
}
