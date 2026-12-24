//! `--set ali.cell_snr=true` end to end on the three synthetic files of the join tests: off, the aligned table has no S/N column and is format 2; on, the
//! `.mzfeat` of `features.align` holds one S/N per cell (finite for a detected cell, NaN for the others), is format 3, and the gap filling keeps it.

use super::{run, table};
use mzlab_feat::table::CELL_DETECTED;

#[test]
fn the_flag_keeps_the_snr_of_detected_cells_through_align_and_gapfill() {
    let off = run("snr_off", &[]);
    let (t, meta) = table(&off, "ali.mzfeat");
    assert!(t.snr.is_empty() && !meta.contains("\"snr\""), "{meta}");
    let on = run("snr_on", &["ali.cell_snr=true"]);
    for name in ["ali.mzfeat", "gap.mzfeat"] {
        let (t, _) = table(&on, name);
        assert_eq!(t.snr.len(), t.state.len(), "{name}");
        let detected = (0..t.state.len()).filter(|&i| t.state[i] == CELL_DETECTED);
        assert!(detected.clone().count() > 0, "{name}");
        for i in detected {
            assert!(
                t.snr[i].is_finite() && t.snr[i] > 0.0,
                "{name} cell {i}: {}",
                t.snr[i]
            );
        }
        // a cell without a detected peak has no S/N (filled cells included)
        assert!((0..t.state.len())
            .filter(|&i| t.state[i] != CELL_DETECTED)
            .all(|i| t.snr[i].is_nan()));
    }
    // the rest of the run folder is the same files: the flag changes the aligned tables only
    assert_eq!(off.len(), on.len());
}

#[test]
fn the_join_keeps_the_snr_too() {
    let on = run("snr_join", &["ali.cell_snr=true", "ali.algorithm=join"]);
    let (t, _) = table(&on, "gap.mzfeat");
    assert_eq!(t.snr.len(), t.state.len());
    assert!((0..t.state.len())
        .filter(|&i| t.state[i] == CELL_DETECTED)
        .all(|i| t.snr[i] > 0.0));
}
