//! `spectra.centroid@1` on a diaPASEF folder: a moving isolation window is joined and the record says it, a plain one is written as it is.

use super::*;

#[path = "../../mzlab-lettori/tests/common_sqlite/mod.rs"]
mod common_sqlite;
use common_sqlite::sweep::{folder, CYCLES, SCANS};

/// The number of spectra written and the record of a run on a folder with windows `height` scans tall, `step` apart.
fn centroided(tag: &str, height: u32, step: f64) -> (usize, String) {
    let d = dir(tag, &[]);
    std::fs::create_dir(d.join("x.d")).unwrap();
    let (tdf, bin) = folder(height, step);
    std::fs::write(d.join("x.d/analysis.tdf"), tdf).unwrap();
    std::fs::write(d.join("x.d/analysis.tdf_bin"), bin).unwrap();
    let plan = r#"{"format":"mzflow/2","inputs":[{"name":"x.d","type":"raw"}],"steps":[
        {"id":"cen","step":"spectra.centroid@1","in":{"source":["file:x.d"]}}]}"#;
    let (done, prov) = run(&d, plan, "w");
    assert!(done.skipped.is_empty(), "{prov}");
    let text = std::fs::read_to_string(d.join("w/cen-x.mzML")).unwrap();
    let _ = std::fs::remove_dir_all(&d);
    (text.matches("<spectrum ").count(), prov)
}

#[test]
fn a_moving_window_is_joined_and_the_record_says_it() {
    let (n, prov) = centroided("sweep", 1, 1.0);
    assert_eq!(n, CYCLES * 6);
    let before = CYCLES * (1 + SCANS as usize);
    let said = format!(r#""moving_windows":{{"joined_to":{n},"spectra":{before}}}"#);
    assert!(prov.replace([' ', '\n'], "").contains(&said), "{prov}");
}

#[test]
fn the_windows_of_a_plain_run_are_written_as_they_are() {
    let (n, prov) = centroided("plain", 20, 24.0);
    assert_eq!(n, CYCLES * 4);
    assert!(!prov.contains("moving_windows"), "{prov}");
}
