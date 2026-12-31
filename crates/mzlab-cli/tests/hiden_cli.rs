//! A folder with a Hiden MASsoft run through the CLI: one mzML from the four files, none from its parts.
#[allow(dead_code)]
#[path = "../../mzlab-lettori/src/hiden/fixture.rs"]
mod fixture;

use std::process::Command;

fn cli(args: &[&std::ffi::OsStr]) -> (bool, String, String) {
    let run = Command::new(env!("CARGO_BIN_EXE_mzlab-cli"))
        .args(args)
        .output()
        .unwrap();
    let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    (run.status.success(), text(&run.stdout), text(&run.stderr))
}

#[test]
fn a_folder_with_a_run_gives_one_mzml() {
    let t = tempfile::tempdir().unwrap();
    let (from, to) = (t.path().join("in"), t.path().join("out"));
    std::fs::create_dir(&from).unwrap();
    for (name, bytes) in fixture::experiment("gas") {
        std::fs::write(from.join(name), bytes).unwrap();
    }
    let (ok, _, said) = cli(&[
        "file".as_ref(),
        "convert".as_ref(),
        "--json".as_ref(),
        "--out".as_ref(),
        to.as_ref(),
        from.as_ref(),
    ]);
    assert!(ok, "{said}");
    let names: Vec<_> = std::fs::read_dir(&to)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| !n.starts_with('.'))
        .collect();
    assert_eq!(names, ["gas.mzML"], "{said}");
    let (ok, list, said) = cli(&[
        "file".as_ref(),
        "list".as_ref(),
        "--json".as_ref(),
        from.as_ref(),
    ]);
    assert!(ok, "{said}");
    assert_eq!(list.matches("\"data\"").count(), 1, "{list}");
}
