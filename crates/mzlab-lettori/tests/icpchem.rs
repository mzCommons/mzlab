//! The `.icp` of the ICP-MS ChemStation (docs/agenti/agilent-icp.md) on invented files: the traces of a run in time, the spectra of a few sweeps, cut and damaged files.
#![cfg(feature = "rare")]

mod common_rare;
#[path = "shared/reader_text.rs"]
mod reader_text;

use common_rare::{icp, FIRST_SWEEP, SWEEP};
use mzlab_core::error::Result;
use mzlab_core::readers::{FileSet, Limits, Member, Reader};
use reader_text::mzml;

fn read_all(files: Vec<(&str, Vec<u8>)>) -> Result<Box<dyn Reader>> {
    let member = |(name, b): (&str, Vec<u8>)| Member {
        name: name.into(),
        dim: b.len() as u64,
        data: Box::new(b),
        sha1: None,
    };
    let members = files.into_iter().map(member).collect();
    mzlab_lettori::open(FileSet { members }, &Limits::sito())
}

fn read(b: Vec<u8>) -> Box<dyn Reader> {
    read_all(vec![("a.icp", b)]).unwrap()
}

/// The values of the trace whose id starts with `id`, to a thousandth.
fn values(l: &mut dyn Reader, id: &str) -> Vec<f64> {
    let all = l.chromatograms(0).unwrap();
    let one = all.iter().find(|c| c.id.starts_with(id)).unwrap();
    let c = l.chromatogram(0, &one.id).unwrap();
    assert_eq!(c.unit, "counts per second");
    let round = |v: &f64| (v * 1e3).round() / 1e3;
    c.intensity.iter().map(round).collect()
}

const LEAD: &str = "SIM SIC Q1=208 ";

#[test]
fn a_run_in_time_is_a_trace_for_each_mass_in_counts_per_second() {
    let mut l = read(icp(6));
    assert_eq!(l.format().id(), "agilent-icp");
    let ids: Vec<String> = (l.chromatograms(0).unwrap().into_iter())
        .map(|c| c.id)
        .collect();
    assert_eq!(
        ids,
        [
            "TIC",
            "BPC",
            "SIM SIC Q1=9 dwell=100 polarity=positive name=Be",
            "SIM SIC Q1=56 dwell=50 polarity=positive name=Fe",
            "SIM SIC Q1=208 dwell=100 polarity=positive name=Pb",
        ]
    );
    assert_eq!(l.index(0).unwrap().len(), 0);
    assert_eq!(values(&mut *l, LEAD), [100., 110., 120., 130., 140., 150.]);
    assert_eq!(values(&mut *l, "SIM SIC Q1=56 "), [400.0; 6]);
    assert_eq!(values(&mut *l, "BPC"), [400.0; 6]);
    assert_eq!(values(&mut *l, "TIC")[..2], [500.0, 520.0]);
    let time = l.chromatogram(0, &ids[4]).unwrap().time;
    assert_eq!(time[..2], [0.025, 0.05]);
    let lost = l.losses(0).unwrap();
    assert_eq!((lost.lost(), lost.cause), (0, ""));
}

#[test]
fn a_few_sweeps_over_a_longer_list_are_spectra() {
    let mut l = read(icp(3));
    let index = l.index(0).unwrap();
    assert_eq!(index.len(), 3);
    assert_eq!((index[1].rt, index[1].polarita), (0.05, 1));
    let s = l.scan(0, 1).unwrap();
    assert_eq!(s.mz, [9.0, 56.0, 208.0]);
    assert_eq!(s.intensity, [10.0, 400.0, 110.0]);
    assert!(!s.profile);
}

#[test]
fn the_mzml_says_what_the_header_does() {
    let text = mzml(&mut *read(icp(6)));
    for word in [
        "startTimeStamp=\"2020-01-02T15:04:00",
        "G0000A",
        "MS:1000059",
        "MS:1000814",
    ] {
        assert!(text.contains(word), "{word}");
    }
}

#[test]
fn a_cut_file_keeps_the_sweeps_before_the_cut() {
    let whole = icp(8);
    // in the table, in the last sweep, after five sweeps and a half
    for (end, left) in [
        (whole.len() - 7, 8),
        (FIRST_SWEEP + 8 * SWEEP - 3, 7),
        (FIRST_SWEEP + 5 * SWEEP + 20, 5),
    ] {
        let mut l = read(whole[..end].to_vec());
        assert_eq!(values(&mut *l, LEAD).len(), left, "{end}");
        assert_eq!(l.losses(0).unwrap().cause.is_empty(), left == 8, "{end}");
    }
}

#[test]
fn a_damaged_sweep_is_left_out_and_said() {
    for at in [0, 16, 24, 26, 30] {
        let mut b = icp(8);
        b[FIRST_SWEEP + 2 * SWEEP + at..][..4].fill(0xff);
        for table in [true, false] {
            if !table {
                b.truncate(FIRST_SWEEP + 8 * SWEEP);
            }
            let mut l = read(b.clone());
            assert_eq!(
                values(&mut *l, LEAD),
                [100., 110., 130., 140., 150., 160., 170.],
                "{at} {table}"
            );
            assert!(!l.losses(0).unwrap().cause.is_empty(), "{at} {table}");
        }
    }
}

#[test]
fn a_mass_changed_by_a_damaged_byte_makes_no_trace() {
    let mut b = icp(8);
    b[FIRST_SWEEP + 2 * SWEEP + 24] ^= 0x10;
    let mut l = read(b);
    assert_eq!(l.chromatograms(0).unwrap().len(), 5);
    assert_eq!(values(&mut *l, LEAD).len(), 7);
    assert!(!l.losses(0).unwrap().cause.is_empty());
}

#[test]
fn a_file_never_closed_is_read_as_far_as_it_goes() {
    let mut b = icp(5);
    b.truncate(FIRST_SWEEP + 5 * SWEEP);
    b[0x104..0x108].fill(0);
    b[0x116..0x11a].fill(0);
    b.extend([0; 4096]);
    assert_eq!(values(&mut *read(b), LEAD).len(), 5);
}

#[test]
fn a_folder_opens_with_its_data_file() {
    let mut steps = vec![0u8; 0x67c];
    steps[..21].copy_from_slice(b"ICP-MS Tune Step Info");
    let files = vec![
        ("RUN.D/acqinfo.icp", steps.clone()),
        ("RUN.D/DATA01.ICP", icp(6)),
        ("RUN.D/QUANT.01", b"results".to_vec()),
    ];
    let mut l = read_all(files).unwrap();
    assert_eq!(l.samples()[0].name, "RUN.D");
    assert_eq!(values(&mut *l, LEAD).len(), 6);
    // the steps of the tune alone hold no data
    let e = read_all(vec![("acqinfo.icp", steps)]).err().unwrap();
    assert!(e.key.starts_with("err.file."), "{}", e.key);
}

#[test]
fn a_file_with_no_whole_sweep_is_refused() {
    let e = read_all(vec![("a.icp", icp(6)[..FIRST_SWEEP + 9].to_vec())]);
    assert_eq!(e.err().unwrap().key, "err.file.exchangeDamaged");
}

/// The LabBook of Qtegra, whose pages are encrypted: the refusal says what to do.
#[test]
fn a_labbook_of_qtegra_is_told_to_be_encrypted() {
    let e = read_all(vec![("run.imexp", vec![7; 64])]).err().unwrap();
    assert_eq!(e.key, "err.file.qtegra");
    assert_eq!(e.params[0].1, "run.imexp");
}
