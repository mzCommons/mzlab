//! `spectra.centroid@1` on a diaPASEF folder whose isolation window moves at every mobility scan (`tests/data/bruker_sweep`, invented numbers, made by
//! `mzlab-lettori/tests/bruker_sweep.rs`): the neighbours are joined and the record says it.

use super::*;

#[test]
fn a_moving_window_is_joined_and_the_record_says_it() {
    let d = dir("sweep", &[]);
    let at = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/data/bruker_sweep/moving.d");
    std::fs::create_dir(d.join("moving.d")).unwrap();
    for name in ["analysis.tdf", "analysis.tdf_bin"] {
        std::fs::copy(at.join(name), d.join("moving.d").join(name)).unwrap();
    }
    let plan = r#"{"format":"mzflow/2","inputs":[{"name":"moving.d","type":"raw"}],"steps":[
        {"id":"cen","step":"spectra.centroid@1","in":{"source":["file:moving.d"]}}]}"#;
    let (done, prov) = run(&d, plan, "w");
    assert!(done.skipped.is_empty(), "{prov}");
    // 4 cycles of an MS1 frame and a frame of 60 windows, joined to 5
    let text = std::fs::read_to_string(d.join("w/cen-moving.mzML")).unwrap();
    assert_eq!(text.matches("<spectrum ").count(), 24);
    let said = r#""moving_windows":{"joined_to":24,"spectra":244}"#;
    assert!(prov.contains(said), "{prov}");
    let _ = std::fs::remove_dir_all(&d);
}
