//! The spectra of a Shimadzu Axima through the CLI (docs/agenti/axima-run.md): a folder gives one mzML for each `.run`, and its `.raw` is not taken for a run of Thermo.
#[path = "../../mzlab-lettori/tests/common_axima/mod.rs"]
mod common_axima;

use std::process::Command;

#[test]
fn a_folder_of_spectra_gives_one_mzml_each() {
    let t = tempfile::tempdir().unwrap();
    let (from, to) = (t.path().join("in"), t.path().join("out"));
    std::fs::create_dir(&from).unwrap();
    for stem in ["A1", "A2"] {
        for (name, bytes) in common_axima::set(stem) {
            std::fs::write(from.join(name), bytes).unwrap();
        }
    }
    let run = Command::new(env!("CARGO_BIN_EXE_mzlab-cli"))
        .args(["file", "convert", "--json", "--out"])
        .arg(&to)
        .arg(&from)
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&run.stderr);
    assert!(run.status.success(), "{said}");
    let mut names: Vec<_> = std::fs::read_dir(&to)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n: &String| !n.starts_with('.'))
        .collect();
    names.sort();
    assert_eq!(names, ["A1.mzML", "A2.mzML"], "{said}");
}

#[test]
fn the_counts_alone_name_the_files_they_lack() {
    let t = tempfile::tempdir().unwrap();
    let f = t.path().join("A1.raw");
    std::fs::write(&f, common_axima::raw()).unwrap();
    let run = Command::new(env!("CARGO_BIN_EXE_mzlab-cli"))
        .args(["file", "info", "--json"])
        .arg(&f)
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&run.stderr);
    assert_eq!(run.status.code(), Some(4), "{said}");
    assert!(
        said.contains("err.file.aximaSet") && said.contains("without .run, .cal"),
        "{said}"
    );
}
