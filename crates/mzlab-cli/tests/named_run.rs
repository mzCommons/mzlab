//! `.` inside the folder of a run is that run: the answer names it, for a person who works in the folder.

use std::process::Command;

#[test]
fn a_dot_inside_a_run_is_the_run() {
    let d = tempfile::tempdir().unwrap();
    let run = d.path().join("Blank 1.d");
    std::fs::create_dir_all(run.join("AcqData")).unwrap();
    std::fs::write(run.join("AcqData/MSScan.bin"), b"cut").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_mzlab-cli"))
        .args(["file", "info", "."])
        .current_dir(&run)
        .output()
        .unwrap();
    // the run is not whole: the message names it
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success() && said.contains("Blank 1.d"),
        "{said}"
    );
}
