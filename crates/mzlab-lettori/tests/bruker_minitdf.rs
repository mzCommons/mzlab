//! The Bruker miniTDF reader on the invented folder of `tests/common_minitdf`.
#![cfg(feature = "bruker")]

mod common_minitdf;

use mzlab_core::error::Result;
use mzlab_core::readers::{FileSet, Limits, Member, Reader};
use mzlab_lettori::open_bare;

fn open(fs: FileSet) -> Result<Box<dyn Reader>> {
    open_bare(fs, &Limits::sito())
}

fn member(name: &str, data: Vec<u8>) -> Member {
    Member {
        name: format!("run/{name}"),
        dim: data.len() as u64,
        data: Box::new(data),
        sha1: None,
    }
}

fn folder(msms_offset: i64) -> FileSet {
    FileSet {
        members: common_minitdf::folder(msms_offset)
            .into_iter()
            .map(|(name, data)| member(name, data))
            .collect(),
    }
}

#[test]
fn reads_the_survey_frame_and_the_product_spectrum() {
    let mut r = open(folder(0)).map_err(|e| e.key).expect("opens");
    let ix: Vec<_> = r.index(0).map_or_else(
        |_| Vec::new(),
        |i| {
            i.iter()
                .map(|e| (e.id.clone(), e.livello, e.polarita, e.rt, e.tic))
                .collect()
        },
    );
    assert_eq!(
        ix,
        vec![
            ("frame=1".to_string(), 1, 1, 1.0, 35.0),
            ("precursor=1".to_string(), 2, 1, 1.0, 16.0)
        ]
    );
    let survey = r.scan(0, 0).map_err(|e| e.key).expect("reads");
    assert_eq!(
        (&survey.mz, &survey.intensity),
        (&vec![8.0, 32.0], &vec![10.0, 25.0])
    );
    // the points before the sum: one for each m/z and mobility scan, with its 1/K0
    let f = r.scan_extra(0, 0, &survey).frame.expect("points");
    assert_eq!(f.mz, vec![8.0, 32.0, 32.0]);
    assert_eq!(
        (f.intensity.wide(), f.mobility.wide()),
        (vec![10.0, 20.0, 5.0], vec![2.0, 2.0, 4.0])
    );
    let s = r.scan(0, 1).map_err(|e| e.key).expect("reads");
    assert_eq!(
        (s.mz.clone(), s.intensity.clone(), s.precursor),
        (vec![150.5, 250.25], vec![7.0, 9.0], Some(500.5))
    );
    let p = r.extra_mzml(&s).precursors;
    assert_eq!(
        p.first()
            .map(|p| (p.charge, p.energy.as_ref().map(|e| e.1))),
        Some((Some(2), Some(30.0)))
    );
    assert!(r.mzml_header(0).is_ok_and(|h| h.is_some()));
    let bpc = r.chromatogram(0, "BPC").map(|c| c.intensity).ok();
    assert_eq!(bpc, Some(vec![25.0]));
}

#[test]
fn a_block_past_the_end_is_left_out_and_counted() {
    let mut r = open(folder(1 << 20)).map_err(|e| e.key).expect("opens");
    assert_eq!(r.missing(0), 1);
    assert_eq!(r.index(0).map(|i| i.len()).ok(), Some(1));
}

#[test]
fn a_table_without_its_bin_names_it() {
    let mut fs = folder(0);
    fs.members
        .retain(|m| !m.name.ends_with("a.ms2spectrum.bin"));
    assert_eq!(
        open(fs).map(|_| ()).map_err(|e| e.key).err(),
        Some("err.file.brukerNoBin")
    );
}

#[test]
fn a_folder_without_the_mobility_calibration_says_so() {
    let mut fs = folder(0);
    fs.members
        .retain(|m| !m.name.ends_with("b.timscalib.parquet"));
    let mut r = open(fs).map_err(|e| e.key).expect("opens");
    let s = r.scan(0, 0).map_err(|e| e.key).expect("reads");
    assert!(r.scan_extra(0, 0, &s).frame.is_none());
    assert_eq!(r.not_carried().len(), 2);
    let whole = open(folder(0)).map_err(|e| e.key).expect("opens");
    assert_eq!(whole.not_carried().len(), 1);
}
