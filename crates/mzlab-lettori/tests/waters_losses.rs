#![cfg(feature = "waters")]
//! `Reader::losses` of the Waters reader on the folder of `flags_folder` (two scanning functions), changed one member at a time: the scans the index lists and the
//! reader does not read are counted, with the key of the cause (a DAT cut short, a function without its DAT, a record width that is not decoded).
mod common_waters;
use common_waters::*;
use mzlab_core::readers::{Limits, Losses, TRUNCATED};

fn losses(files: Vec<(String, Vec<u8>)>) -> Losses {
    let mut l = mzlab_lettori::open_bare(file_set(files), &Limits::sito())
        .unwrap_or_else(|e| panic!("{}", e.key));
    let n = l.index(0).unwrap().len();
    let x = l.losses(0).unwrap();
    assert_eq!(x.read, n, "read is the index");
    x
}

fn member(files: &[(String, Vec<u8>)], name: &str) -> Vec<u8> {
    files.iter().find(|f| f.0 == name).unwrap().1.clone()
}

fn scans(files: &[(String, Vec<u8>)], k: u32) -> usize {
    member(files, &format!("_FUNC{k:03}.IDX")).len() / 22
}

#[test]
fn a_whole_folder_loses_nothing() {
    let f = flags_folder(0x4C);
    let n = scans(&f, 1) + scans(&f, 2);
    assert_eq!(losses(f), Losses::complete(n));
}

#[test]
fn a_scanning_function_without_its_dat_is_counted() {
    let f = flags_folder(0x4C);
    let (n1, n2) = (scans(&f, 1), scans(&f, 2));
    let f: Vec<_> = f.into_iter().filter(|x| x.0 != "_FUNC002.DAT").collect();
    let x = losses(f);
    assert_eq!(
        (x.declared, x.read, x.cause),
        (n1 + n2, n1, "warn.file.memberMissing")
    );
}

#[test]
fn a_record_width_not_decoded_is_counted() {
    // function 2 rewritten with 10-byte records (none of 6, 8, 12): the first 10 bytes of each 12-byte record, offsets moved to match
    let mut f = flags_folder(0x4C);
    let (n1, n2) = (scans(&f, 1), scans(&f, 2));
    let (dat, mut idx) = (member(&f, "_FUNC002.DAT"), member(&f, "_FUNC002.IDX"));
    let per = dat.len() / n2;
    let mut d10 = Vec::new();
    for k in 0..n2 {
        for r in dat[k * per..(k + 1) * per].chunks(12) {
            d10.extend_from_slice(&r[..10]);
        }
        let off = (k * per / 12 * 10) as u32;
        idx[k * 22..k * 22 + 4].copy_from_slice(&off.to_le_bytes());
    }
    for (name, b) in [("_FUNC002.DAT", d10), ("_FUNC002.IDX", idx)] {
        f.iter_mut().find(|x| x.0 == name).unwrap().1 = b;
    }
    let x = losses(f);
    assert_eq!(
        (x.declared, x.read, x.cause),
        (n1 + n2, n1, "warn.file.recordWidth")
    );
}

#[test]
fn scans_past_a_cut_dat_keep_the_truncated_key() {
    let mut f = flags_folder(0x4C);
    let n = scans(&f, 1) + scans(&f, 2);
    let dat = member(&f, "_FUNC001.DAT");
    f.iter_mut().find(|x| x.0 == "_FUNC001.DAT").unwrap().1 = dat[..dat.len() - 8].to_vec();
    let x = losses(f);
    assert_eq!((x.declared, x.read, x.cause), (n, n - 1, TRUNCATED));
}

/// The folder of `folder_file`: function 1 scans, function 2 is an MRM of two channels, three scans each.
fn mrm_without(gone: &str) -> Losses {
    losses(folder_file().into_iter().filter(|x| x.0 != gone).collect())
}

#[test]
fn an_mrm_function_without_a_member_is_counted() {
    assert_eq!(mrm_without(""), Losses::complete(3));
    let x = mrm_without("_FUNC002.DAT");
    assert_eq!(
        (x.declared, x.read, x.cause),
        (6, 3, "warn.file.memberMissing")
    );
    // without the index its scans cannot be counted: at least one
    let x = mrm_without("_FUNC002.IDX");
    assert_eq!((x.lost(), x.cause), (1, "warn.waters.damaged"));
}

/// The MRM function alone, as function 1.
fn mrm_only() -> Vec<(String, Vec<u8>)> {
    let f = folder_file();
    let inf = member(&f, "_FUNCTNS.INF")[416..].to_vec();
    vec![
        ("_FUNCTNS.INF".into(), inf),
        ("_FUNC001.DAT".into(), member(&f, "_FUNC002.DAT")),
        ("_FUNC001.IDX".into(), member(&f, "_FUNC002.IDX")),
        ("_HEADER.TXT".into(), member(&f, "_HEADER.TXT")),
    ]
}

#[test]
fn an_mrm_folder_counts_its_scans_as_cycles() {
    assert_eq!(losses_of_cycles(mrm_only()), Losses::complete(0));
    let mut f = mrm_only();
    f[1].1.truncate(20);
    let x = losses_of_cycles(f);
    assert_eq!(x, Losses::of(3, 2, TRUNCATED).in_cycles());
}

fn losses_of_cycles(files: Vec<(String, Vec<u8>)>) -> Losses {
    mzlab_lettori::open_bare(file_set(files), &Limits::sito())
        .unwrap_or_else(|e| panic!("{}", e.key))
        .losses(0)
        .unwrap()
}

#[test]
fn a_damaged_mrm_scan_leaves_every_channel_and_is_counted() {
    let mut f = mrm_only();
    // the first channel of the second scan holds a value no detector gives
    f[1].1[8..12].copy_from_slice(&0x5a5a_5a5au32.to_le_bytes());
    let mut l = mzlab_lettori::open_bare(file_set(f), &Limits::sito()).unwrap();
    assert_eq!(
        l.losses(0).unwrap(),
        Losses::of(3, 2, "warn.waters.damaged").in_cycles()
    );
    let ids: Vec<_> = l.chromatograms(0).unwrap();
    for c in ids.iter().filter(|c| c.id.starts_with("SRM")) {
        let c = l.chromatogram(0, &c.id).unwrap();
        assert_eq!(c.time, [f64::from(RT[0]), f64::from(RT[2])]);
        assert!(c.intensity.iter().all(|y| *y < 1000.0), "{:?}", c.intensity);
    }
    let doc = l.method(0).unwrap();
    assert!(
        doc.contains("function 1: 1 damaged scans left out"),
        "{doc}"
    );
}

#[test]
fn a_cut_table_of_energies_or_names_is_told() {
    let mut f = mrm_only();
    f.push(("_FUNC001.EE".into(), vec![0u8; 10]));
    f.push(("_FUNC001.CMP".into(), vec![b'a'; 12 + 1024 + 700]));
    let mut l = mzlab_lettori::open_bare(file_set(f), &Limits::sito()).unwrap();
    let doc = l.method(0).unwrap();
    assert!(
        doc.contains("_FUNC001.EE holds the energies of 0 of 2 channels"),
        "{doc}"
    );
    assert!(
        doc.contains("_FUNC001.CMP holds the names of 1 of 2 channels"),
        "{doc}"
    );
    assert_eq!(l.losses(0).unwrap(), Losses::complete(0));
}
