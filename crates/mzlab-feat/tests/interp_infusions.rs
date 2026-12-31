//! Several infusion files of the parent make one MSn tree and one `parentmsn/1` list (`interp::tree::library_of`): the same path of the filter string is
//! one spectrum, another collision energy another one, and one file alone gives the tree it always gave. Synthetic data only.
#![cfg(feature = "interp")]

use mzlab_core::idxread::Index;
use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};
use mzlab_core::upload::prepare;
use mzlab_feat::finder_base::ms2::Consensus;
use mzlab_feat::finder_base::series;
use mzlab_feat::interp::tree::library_of;

/// The ion of the parent: C14H15N3O5, [M+H]+ at 306.1084.
const PARENT: &str = r#"{"neutral":"C14H15N3O5"}"#;

/// An infusion: one survey scan and `n` MS2 scans of the ion at the energy `ce`, each with the three fragments `frag` (m/z, intensity).
fn infusion(ce: u32, n: usize, frag: &[(f64, f32)]) -> Index<Vec<u8>> {
    let mut w = MzmlWriter::new(
        Vec::new(),
        &Header {
            run: "inf".into(),
            ..Default::default()
        },
    )
    .unwrap();
    w.open_spectra(n + 1).unwrap();
    let mut spectrum = |i: usize, level: u8, mz: Vec<f64>, intensity: Vec<f32>| {
        let filter = if level == 1 {
            "FTMS + p ESI Full ms [50.0000-400.0000]".to_string()
        } else {
            format!("FTMS + p ESI d Full ms2 306.1084@cid{ce}.00 [50.0000-400.0000]")
        };
        w.spectrum(&Spectrum {
            index: i,
            id: format!("scan={}", i + 1),
            level,
            rt: 0.1 * (i + 1) as f64,
            polarity: 1,
            filter,
            precursor: (level == 2).then_some(306.1084),
            mz,
            intensity,
            ..Spectrum::default()
        })
        .unwrap();
    };
    spectrum(0, 1, vec![306.1084], vec![1e6]);
    for i in 0..n {
        spectrum(
            i + 1,
            2,
            frag.iter().map(|f| f.0).collect(),
            frag.iter().map(|f| f.1).collect(),
        );
    }
    w.close_spectra().unwrap();
    let mzml = w.finish().unwrap();
    let mut src = mzml.clone();
    let p = prepare(&mut src, mzml.len() as u64, "inf.mzML").unwrap();
    let idx = build_mzml_to_vec(&p.table, &mzml, 64 << 20).unwrap().0;
    Index::open(idx.clone(), idx.len() as u64).unwrap()
}

#[test]
fn two_files_at_two_energies_are_two_spectra_of_one_tree() {
    let parent = series::parent(PARENT).unwrap();
    let dda = Consensus::default();
    let mut both = vec![
        infusion(30, 3, &[(244.0604, 500.0), (261.0870, 1000.0)]),
        infusion(45, 2, &[(217.1190, 800.0), (261.0870, 100.0)]),
    ];
    let (nodes, _, tree, spectra) = library_of(&mut both, &parent, &dda).unwrap();
    assert!(tree.is_some());
    assert!(nodes.len() >= 3, "the parent and one node for each energy");
    assert_eq!(spectra.len(), 2);
    let by = |ce: f64| spectra.iter().find(|s| s.energy == ce).unwrap();
    assert_eq!((by(30.0).scans, by(45.0).scans), (3, 2));
    assert_eq!(by(30.0).level, 2);
    assert_eq!(by(30.0).mz.len(), 2);
    // the file alone gives its own spectrum and nothing else
    let mut one = vec![infusion(45, 2, &[(217.1190, 800.0), (261.0870, 100.0)])];
    let (_, _, _, alone) = library_of(&mut one, &parent, &dda).unwrap();
    assert_eq!(alone.len(), 1);
    // the calibration of the tree follows its scans, so the precursor may move by a fraction of a ppm
    let (a, b) = (&alone[0], by(45.0));
    assert_eq!(
        (&a.id, a.scans, &a.mz, &a.formulas),
        (&b.id, b.scans, &b.mz, &b.formulas)
    );
    assert!((a.precursor_mz - b.precursor_mz).abs() < 306.1 * 2e-6);
}

#[test]
fn the_same_energy_in_two_files_is_one_spectrum() {
    let parent = series::parent(PARENT).unwrap();
    let frag = [(244.0604, 500.0), (261.0870, 1000.0)];
    let mut both = vec![infusion(30, 2, &frag), infusion(30, 3, &frag)];
    let (_, _, _, spectra) = library_of(&mut both, &parent, &Consensus::default()).unwrap();
    assert_eq!(spectra.len(), 1);
    assert_eq!(spectra[0].scans, 5);
}

#[test]
fn without_an_infusion_there_is_nothing() {
    let parent = series::parent(PARENT).unwrap();
    let mut none: Vec<Index<Vec<u8>>> = vec![];
    let (nodes, entries, tree, spectra) =
        library_of(&mut none, &parent, &Consensus::default()).unwrap();
    assert!(nodes.is_empty() && entries.is_empty() && tree.is_none() && spectra.is_empty());
}
