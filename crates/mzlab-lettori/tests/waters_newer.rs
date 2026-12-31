#![cfg(feature = "waters")]
//! A folder whose `_HEADER.TXT` states a version no real file showed is read with the known layout, and the method says so.
mod common_waters;
use common_waters::*;
use mzlab_core::readers::Limits;

fn method(version: &str) -> String {
    let (mut dat, mut idx) = (Vec::new(), Vec::new());
    for rt in RT {
        idx.extend(idx_row_word(dat.len() as u32, 0x1800_0001, 900.0, rt));
        dat.extend(word_int(900).to_le_bytes());
        dat.extend(word_mz(300.0).to_le_bytes());
    }
    let files = vec![
        (
            "_FUNCTNS.INF".into(),
            function_record(0x12, 0x25, 1.0, &[(100.0, 1000.0, 0.0)]),
        ),
        ("_FUNC001.DAT".into(), dat),
        ("_FUNC001.IDX".into(), idx),
        (
            "_HEADER.TXT".into(),
            format!("$$ Version: {version}\r\n$$ Cal Function 1: 0,1,T1\r\n").into_bytes(),
        ),
    ];
    let mut l = mzlab_lettori::open_bare(file_set(files), &Limits::sito())
        .unwrap_or_else(|e| panic!("{}", e.key));
    assert_eq!(l.index(0).unwrap().len(), 3);
    l.method(0).unwrap()
}

#[test]
fn a_newer_version_is_read_and_said() {
    assert!(method("02.00").contains("meta.versionGuessed"));
    assert!(!method("01.00").contains("meta.versionGuessed"));
}

#[test]
fn a_spectrum_names_its_function_as_msconvert_does() {
    let (mut dat, mut idx) = (Vec::new(), Vec::new());
    idx.extend(idx_row_word(0, 0x1800_0001, 900.0, RT[0]));
    dat.extend(word_int(900).to_le_bytes());
    dat.extend(word_mz(300.0).to_le_bytes());
    let files = vec![
        (
            "_FUNCTNS.INF".into(),
            function_record(0x12, 0x25, 1.0, &[(100.0, 1000.0, 0.0)]),
        ),
        ("_FUNC001.DAT".into(), dat),
        ("_FUNC001.IDX".into(), idx),
    ];
    let mut l = mzlab_lettori::open_bare(file_set(files), &Limits::sito())
        .unwrap_or_else(|e| panic!("{}", e.key));
    let s = l.scan(0, 0).unwrap();
    assert_eq!(l.scan_extra(0, 0, &s).preset, Some(1));
}
