//! `tools/raw_layout_check.py` walks every block of a `.raw` as instruments chain them. Every file of the set passes; a file with one block moved does
//! not. The tool passes on public instrument files, which the readers' own tests cannot say of a synthetic one. Invented numbers.
#![allow(clippy::unwrap_used)]
use mzlab_rawsynth::tsq::Raw;
use mzlab_rawsynth::{set, Checksum, RawWriter};
use std::path::{Path, PathBuf};
use std::process::Command;

fn check(files: &[PathBuf]) -> (bool, String) {
    let tool = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/raw_layout_check.py");
    let out = Command::new("python3")
        .arg(tool)
        .args(files)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    (
        out.status.success(),
        text + &String::from_utf8_lossy(&out.stderr),
    )
}

/// `files` in a folder of this process.
fn write(folder: &str, files: impl IntoIterator<Item = (String, Vec<u8>)>) -> Vec<PathBuf> {
    let dir = std::env::temp_dir().join(format!("{folder}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    files
        .into_iter()
        .map(|(name, bytes)| {
            let path = dir.join(name);
            std::fs::write(&path, bytes).unwrap();
            path
        })
        .collect()
}

#[test]
fn the_blocks_of_every_file_follow_one_another() {
    let mut all: Vec<(String, Vec<u8>)> = set::files()
        .into_iter()
        .map(|f| (f.name.to_string(), f.bytes))
        .collect();
    for version in [57, 60, 62, 63] {
        let mut raw = Raw::tsq(version, 3);
        raw.analog = vec![true];
        raw.trailer = vec![(12.5, 1), (13.5, 2), (14.5, 3)];
        all.push((format!("tsq_{version}.raw"), raw.bytes()));
    }
    let mut optical = RawWriter::memory(66, "synthetic");
    optical
        .uv_channels(&[(0.0, vec![1.0; 3]), (0.1, vec![2.0; 3])])
        .unwrap();
    all.push((
        "uv_channels.raw".into(),
        optical.bytes_with(None, Checksum::Right),
    ));
    let mut inputs = RawWriter::memory(66, "synthetic");
    inputs
        .analog_inputs(&[(0.0, vec![0.1; 2]), (0.1, vec![0.2; 2])])
        .unwrap();
    all.push((
        "analog_inputs.raw".into(),
        inputs.bytes_with(None, Checksum::Right),
    ));
    let files = write("rawsynth-layout", all);
    let (ok, text) = check(&files);
    assert!(ok, "{text}");
    std::fs::remove_dir_all(files[0].parent().unwrap()).unwrap();
}

#[test]
fn a_block_out_of_place_is_named() {
    let mut raw = Raw::tsq(63, 3);
    raw.checksum = Checksum::Right;
    raw.stray_first = true;
    let files = write("rawsynth-stray", [("stray.raw".to_string(), raw.bytes())]);
    let (ok, text) = check(&files);
    assert!(
        !ok && text.contains("BAD stray.raw: the file ends"),
        "{text}"
    );
    std::fs::remove_dir_all(files[0].parent().unwrap()).unwrap();
}
