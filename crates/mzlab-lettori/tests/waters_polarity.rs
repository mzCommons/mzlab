#![cfg(feature = "waters")]
//! A Waters folder with no `Polarity` line (UNIFI exports) takes it from the ion mode of each record of `_FUNCTNS.INF`; the text wins when there is one.
mod common_waters;
use common_waters::*;
use mzlab_core::readers::Limits;

/// The polarities of the scans and the chromatogram ids of the folder, whose scanning function has the ion mode `mode`.
fn read(mode: u16, extern_inf: Option<&str>) -> (Vec<i8>, Vec<String>) {
    let mut f = folder_file();
    let list = &mut f.iter_mut().find(|(n, _)| n == "_FUNCTNS.INF").unwrap().1;
    list[..2].copy_from_slice(&(0x2412u16 | (mode << 5)).to_le_bytes());
    if let Some(t) = extern_inf {
        f.push(("_extern.inf".into(), t.as_bytes().to_vec()));
    }
    let mut l = mzlab_lettori::open_bare(file_set(f), &Limits::sito())
        .unwrap_or_else(|e| panic!("{}", e.key));
    let scans = l.index(0).unwrap().iter().map(|s| s.polarita).collect();
    let ids = l
        .chromatograms(0)
        .unwrap()
        .into_iter()
        .map(|c| c.id)
        .collect();
    (scans, ids)
}

#[test]
fn a_folder_without_the_line_has_the_polarity_of_its_function_record() {
    for (mode, want) in [(8, 1), (9, -1), (6, 1), (11, -1), (0, 0), (14, 0)] {
        let (scans, _) = read(mode, None);
        assert!(
            !scans.is_empty() && scans.iter().all(|p| *p == want),
            "mode {mode}: {scans:?}"
        );
    }
}

#[test]
fn the_channels_of_a_targeted_function_have_it_too() {
    // the SRM function of the invented folder is stored as ES-
    let (_, ids) = read(8, None);
    let srm: Vec<_> = ids.iter().filter(|i| i.starts_with("SRM SIC")).collect();
    assert!(
        !srm.is_empty() && srm.iter().all(|i| i.contains("polarity=negative")),
        "{ids:?}"
    );
}

#[test]
fn the_text_wins_over_the_function_record() {
    let (scans, _) = read(9, Some("Polarity\t\t\tES+\r\n"));
    assert!(scans.iter().all(|p| *p == 1), "{scans:?}");
}
