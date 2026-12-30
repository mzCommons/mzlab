//! A Hiden MASsoft run through the registry and in its folder, and one file of it alone in the module it goes to by its name. Invented numbers only.
#![cfg(any(
    feature = "misc",
    feature = "thermo",
    feature = "traces",
    feature = "tutte"
))]
#[allow(dead_code)]
#[path = "../src/hiden/fixture.rs"]
mod fixture;

use fixture::experiment;
use mzlab_core::readers::{FileSet, Limits, Member, Reader};

fn open(files: Vec<(String, Vec<u8>)>) -> Result<Box<dyn Reader>, String> {
    let member = |(name, b): (String, Vec<u8>)| Member {
        name,
        dim: b.len() as u64,
        data: Box::new(b),
        sha1: None,
    };
    let members = files.into_iter().map(member).collect();
    mzlab_lettori::open(FileSet { members }, &Limits::sito()).map_err(|e| e.to_string())
}

#[test]
#[cfg(any(feature = "misc", feature = "tutte"))]
fn the_four_files_are_one_run_in_any_order() {
    for turn in 0..4 {
        let mut files = experiment("day/gas").to_vec();
        files.rotate_left(turn);
        let mut r = open(files).unwrap();
        assert_eq!(r.format().id(), "hiden-massoft");
        let traces = r.chromatograms(0).unwrap();
        // beside the total and the base peak of the sweeps
        let masses = traces.iter().filter(|t| t.id.starts_with("SIM"));
        assert_eq!(masses.count(), 2);
        assert_eq!(r.index(0).unwrap().len(), 3);
        let s = r.scan(0, 1).unwrap();
        assert_eq!(s.mz, [10.0, 10.25, 10.5, 10.75, 11.0]);
        assert_eq!(s.intensity, [0.0, 1.0, 5.0, 1.0, 0.0]);
        assert_eq!(r.losses(0).unwrap().cause, "");
    }
}

#[test]
#[cfg(any(feature = "thermo", feature = "tutte"))]
fn a_dat_alone_names_the_file_it_lacks() {
    let [dat, ..] = experiment("day/gas");
    let e = open(vec![dat]).err().unwrap();
    assert!(
        e.contains("err.file.massoftSet") && e.contains("gas.dat"),
        "{e}"
    );
    assert!(e.contains(".scn"), "{e}");
}

#[test]
#[cfg(any(feature = "traces", feature = "tutte"))]
fn a_list_of_scans_alone_names_the_file_it_lacks() {
    let [_, scn, ..] = experiment("day/gas");
    let e = open(vec![scn]).err().unwrap();
    assert!(
        e.contains("err.file.massoftSet") && e.contains("gas.scn"),
        "{e}"
    );
    assert!(e.contains(".dat"), "{e}");
}

#[test]
fn the_folder_gives_the_files_of_a_run() {
    use mzlab_lettori::pair::{is_part_in_dir, others_in_dir};
    let d = std::env::temp_dir().join(format!("mzlab-hiden-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let at = |n: &str| d.join(n);
    for n in [
        "a.dat", "a.SCN", "a.exp", "a.env", "b.scn", "c.dat", "c.env",
    ] {
        std::fs::write(at(n), b"x").unwrap();
    }
    let parts = ["a.SCN", "a.exp", "a.env"].map(at);
    assert_eq!(others_in_dir(&at("a.dat")), parts);
    assert!(parts.iter().all(|p| is_part_in_dir(p)));
    // files of other makers
    assert!(others_in_dir(&at("c.dat")).is_empty());
    assert!(!is_part_in_dir(&at("b.scn")) && !is_part_in_dir(&at("a.dat")));
    std::fs::remove_dir_all(&d).unwrap();
}
