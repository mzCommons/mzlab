#![cfg(feature = "waters")]
//! A SIR function (type 1) is channels of one mass each, whatever its Q3 slot holds: its 2-byte records are read as traces, not as spectra.
mod common_waters;
use common_waters::*;
use mzlab_core::readers::Limits;

#[test]
fn a_sir_function_gives_one_trace_per_mass() {
    let inf = function_record(0x21, 0x09, 0.5, &[(163.0, 0.1, 0.05)]);
    let (mut dat, mut idx) = (Vec::new(), Vec::new());
    for (k, rt) in RT.iter().enumerate() {
        let value = 100 + k as u16;
        idx.extend(idx_row_word(
            dat.len() as u32,
            0x0800_0001,
            f32::from(value),
            *rt,
        ));
        // 13-bit mantissa above a 3-bit power of 4
        dat.extend((value << 3).to_le_bytes());
    }
    let files = vec![
        ("_FUNCTNS.INF".into(), inf),
        ("_FUNC001.DAT".into(), dat),
        ("_FUNC001.IDX".into(), idx),
    ];
    let mut l = mzlab_lettori::open_bare(file_set(files), &Limits::sito())
        .unwrap_or_else(|e| panic!("{}", e.key));
    assert!(l.index(0).unwrap().is_empty());
    let id = l
        .chromatograms(0)
        .unwrap()
        .into_iter()
        .find(|c| c.id.starts_with("SIM SIC Q1=163 "))
        .expect("an ion trace")
        .id;
    assert_eq!(
        l.chromatogram(0, &id).unwrap().intensity,
        [100.0, 101.0, 102.0]
    );
    assert!(l.method(0).unwrap().contains("\"SIR\""));
    // the page lists the ion among the transitions, as it does for msconvert's file: by this spelling of its id
    assert!(mzlab_core::mzmlhead::chromid::is_sim(&id));
}

#[test]
fn a_folder_with_no_data_of_its_functions_says_so() {
    let files = vec![("_FUNCTNS.INF".into(), function_record(0x12, 0x25, 1.0, &[]))];
    let e = mzlab_lettori::open_bare(file_set(files), &Limits::sito()).err();
    assert_eq!(e.expect("refused").key, "err.file.noFunctionData");
}
