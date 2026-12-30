//! Mixed native inputs and access boundaries, using invented libraries only.
#![cfg(not(target_arch = "wasm32"))]
use mzlab_lib::import::{publish_paths, Report};
use mzlab_lib::libmatch_req::match_files;
use std::{fs, path::PathBuf};

const MSP: &str = "Name: Alpha\nPrecursorMZ: 300\nNum Peaks: 2\n80 10\n90 30\n";
const MGF: &str = "BEGIN IONS\nTITLE=Beta\nPEPMASS=310\n50 100\n60 70\nEND IONS\n";

struct Sandbox(PathBuf);
impl Sandbox {
    fn new(case: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("mixed-{case}-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        fs::create_dir(dir.join("out")).unwrap();
        Self(dir)
    }
}
impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn mixed_inputs_are_searchable_and_skips_count_toward_duplicate_positions() {
    let dir = Sandbox::new("match");
    let data = dir.0.join("data");
    let out = dir.0.join("out");
    fs::create_dir_all(data.join("nested")).unwrap();
    fs::write(data.join("nested/b.mgf"), MGF).unwrap();
    fs::write(data.join("a.msp"), MSP).unwrap();
    fs::write(data.join("bad.mzlib"), b"broken").unwrap();
    let rows = publish_paths(
        &[dir.0.join("missing"), data.clone(), data.join("a.msp")],
        &out,
        |_| true,
    )
    .unwrap();
    assert_eq!(rows.len(), 5);
    assert!(rows[0].result.is_err() && rows[2].result.is_err());
    assert_eq!(rows[1].source, 1);
    assert_eq!(rows[3].source, 1);
    assert_eq!(rows[3].input, data.join("nested/b.mgf"));
    assert_eq!(rows[4].source, 2);
    assert_eq!(rows[4].result, Ok(Report::Duplicate { first: 1 }));
    assert!(rows[4].destination.is_none());
    assert_eq!(fs::read_dir(&out).unwrap().count(), 2);
    for (i, query, name) in [
        (1, r#"{"prec":300,"mz":[80,90],"it":[10,30]}"#, "Alpha"),
        (3, r#"{"prec":310,"mz":[50,60],"it":[100,70]}"#, "Beta"),
    ] {
        let path = rows[i].destination.as_ref().unwrap();
        let text = match_files(std::slice::from_ref(path), query).unwrap();
        assert!(text.contains(name), "{text}");
    }
}

#[test]
fn a_denied_child_or_destination_prevents_any_publication() {
    let dir = Sandbox::new("policy");
    let out = dir.0.join("out");
    let inputs = [dir.0.join("data")];
    fs::create_dir(&inputs[0]).unwrap();
    fs::write(inputs[0].join("a.msp"), MSP).unwrap();
    fs::write(inputs[0].join("b.mgf"), MGF).unwrap();
    for denied in [
        inputs[0].join("b.mgf"),
        out.join("library-000002.mzlib"),
        out.clone(),
    ] {
        assert!(publish_paths(&inputs, &out, |p| p != denied).is_err());
        assert_eq!(fs::read_dir(&out).unwrap().count(), 0);
    }
}

#[cfg(unix)]
#[test]
fn a_link_to_a_file_or_folder_is_not_followed() {
    use std::os::unix::fs::symlink;
    let dir = Sandbox::new("links");
    let data = dir.0.join("data");
    fs::create_dir(&data).unwrap();
    let file = dir.0.join("library.msp");
    fs::write(&file, MSP).unwrap();
    symlink(file, data.join("a.msp")).unwrap();
    symlink(&dir.0, data.join("cycle")).unwrap();
    let rows = publish_paths(&[data], &dir.0.join("out"), |_| true).unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows
        .iter()
        .all(|r| r.result.is_err() && r.destination.is_none()));
}
