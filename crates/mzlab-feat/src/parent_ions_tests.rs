use super::*;

/// The ions `tp.fragscan` takes from the MS2 of the parent: the level-2 spectra of its precursor, the strongest peaks, none at the precursor.
#[test]
fn the_ions_of_the_parent_ms2_are_its_strong_peaks_under_the_precursor() {
    let doc = |level: u8, pre: f64, peaks: &str| {
        format!(r#"{{"level":{level},"precursor_mz":{pre},"peaks":{peaks}}}"#)
    };
    let list = [
        doc(
            2,
            305.0987,
            "[[261.08,100],[244.06,47.5],[217.12,3],[304.1,60],[150.01,12]]",
        ),
        // another energy: the same peak keeps the higher share; a spectrum of another precursor and a level-3 one say nothing
        doc(2, 305.0987, "[[261.08,30],[217.12,20]]"),
        doc(2, 244.06, "[[100.0,100]]"),
        doc(3, 305.0987, "[[90.0,100]]"),
    ];
    let meta = mzlab_core::json::parse(
        format!(
            r#"{{"interp":{{"parent":{{"infusions":1,"msn":[{}]}}}}}}"#,
            list.join(",")
        )
        .as_bytes(),
    )
    .unwrap();
    // 304.1 is within 1.5 Da of the precursor; 217.12 reaches 20 % in the second spectrum; 3 % alone would not count
    assert_eq!(
        ions_of(&meta, 305.0987),
        vec![150.01, 217.12, 244.06, 261.08]
    );
    assert!(ions_of(&meta, 400.0).is_empty());
    assert!(ions_of(&mzlab_core::json::parse(b"{}").unwrap(), 305.0987).is_empty());
}
