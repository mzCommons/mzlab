#![cfg(feature = "waters")]
//! A scan the instrument wrote with no peaks: a row of the index with 0 records, a mark and a time. It is an empty spectrum with its header (as msconvert
//! writes it), never a scan that disappears; a row lost with a cut DAT stays lost, and a row never written stays out.
mod common_waters;
use common_waters::*;
use mzlab_core::readers::{Limits, Reader};

const ROW: usize = 22;

fn open(files: Vec<(String, Vec<u8>)>) -> Box<dyn Reader> {
    mzlab_lettori::open_bare(file_set(files), &Limits::sito())
        .unwrap_or_else(|e| panic!("{}", e.key))
}

fn bytes<'a>(files: &'a mut [(String, Vec<u8>)], name: &str) -> &'a mut Vec<u8> {
    &mut files.iter_mut().find(|f| f.0 == name).unwrap().1
}

/// The folder of `common_waters` with one more index row of function 1 between scans 1 and 2, at the offset of scan 2.
fn with_row(word: u32, rt: f32) -> Vec<(String, Vec<u8>)> {
    let mut f = folder_file();
    let idx = bytes(&mut f, "_FUNC001.IDX");
    let next = u32::from_le_bytes(idx[ROW..ROW + 4].try_into().unwrap());
    let row = idx_row_word(next, word, 0.0, rt);
    idx.splice(ROW..ROW, row);
    f
}

#[test]
fn a_scan_with_no_peaks_is_an_empty_spectrum_with_its_header() {
    for mark in [0x18, 0x4C, 0x5C] {
        let mut l = open(with_row(mark << 24, 0.75));
        let index = l.index(0).unwrap().to_vec();
        assert_eq!(index.len(), RT.len() + 1);
        assert_eq!(index[1].id, "function=1 process=0 scan=2");
        assert_eq!((index[1].rt, index[1].tic), (0.75, 0.0));
        let s = l.scan(0, 1).unwrap();
        assert!(s.mz.is_empty() && s.intensity.is_empty());
        assert_eq!((s.level, s.rt), (index[0].livello, 0.75));
        // the scan after it keeps its own points
        let s = l.scan(0, 2).unwrap();
        assert_eq!(s.id, "function=1 process=0 scan=3");
        assert_eq!(s.mz.len(), peaks(1).len());
        let n = l.losses(0).unwrap();
        assert_eq!((n.lost(), n.read), (0, RT.len() + 1));
    }
}

#[test]
fn a_row_never_written_stays_out() {
    let mut l = open(with_row(0, 0.0));
    assert_eq!(l.index(0).unwrap().len(), RT.len());
}

#[test]
fn a_scan_past_the_end_of_a_cut_dat_is_lost_and_not_empty() {
    let mut f = with_row(0x18 << 24, 0.75);
    let dat = bytes(&mut f, "_FUNC001.DAT");
    let n = dat.len();
    dat.truncate(n - 8);
    let mut l = open(f);
    assert_eq!(l.index(0).unwrap().len(), RT.len());
    assert_eq!(l.losses(0).unwrap().lost(), 1);
}
