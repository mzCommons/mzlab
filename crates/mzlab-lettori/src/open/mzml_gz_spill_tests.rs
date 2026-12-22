//! The temp file of the native gzip inflate: same bytes as the plain data, and none left behind on success, error or a cut stream.

use super::*;
use flate2::write::GzEncoder;
use flate2::Compression;

fn gz(b: &[u8]) -> Vec<u8> {
    let mut e = GzEncoder::new(Vec::new(), Compression::default());
    e.write_all(b).unwrap();
    e.finish().unwrap()
}

fn member(b: Vec<u8>) -> Member {
    Member {
        name: "a.gz".into(),
        dim: b.len() as u64,
        data: Box::new(b),
        sha1: None,
    }
}

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mzlab_spill_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn left(d: &Path) -> usize {
    std::fs::read_dir(d).unwrap().count()
}

fn data() -> Vec<u8> {
    (0..300_000u32)
        .flat_map(|i| (i % 251).to_le_bytes())
        .collect()
}

#[test]
fn the_file_holds_the_inflated_bytes_and_goes_with_the_reader() {
    let d = scratch("ok");
    let plain = data();
    let (mut r, n) = inflate_in(member(gz(&plain)), &d).unwrap();
    assert_eq!(n, plain.len() as u64);
    assert_eq!(left(&d), 1);
    let mut back = vec![0u8; plain.len()];
    r.read_at(0, &mut back).unwrap();
    assert_eq!(back, plain);
    drop(r);
    assert_eq!(left(&d), 0);
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn no_file_is_left_after_an_error_or_a_cut_stream() {
    let d = scratch("err");
    let good = gz(&data());
    // nothing inflates
    let e = inflate_in(member(good[..12].to_vec()), &d).err().unwrap();
    assert_eq!(e.key, "err.file.zlib");
    assert_eq!(left(&d), 0);
    // garbage after the header
    let mut bad = good.clone();
    for b in &mut bad[30..60] {
        *b ^= 0xff;
    }
    assert!(inflate_in(member(bad), &d).is_err());
    assert_eq!(left(&d), 0);
    // a cut stream keeps what it inflated, and still cleans up on drop
    let (r, n) = inflate_in(member(good[..good.len() * 3 / 4].to_vec()), &d).unwrap();
    assert!(n > 0 && n < data().len() as u64);
    assert_eq!(left(&d), 1);
    drop(r);
    assert_eq!(left(&d), 0);
    std::fs::remove_dir_all(&d).unwrap();
}

#[cfg(unix)]
#[test]
fn a_stream_larger_than_the_free_disk_is_an_orderly_refusal() {
    let d = scratch("full");
    let mut g = gz(b"hello world hello world");
    // ISIZE claims 1 EiB-ish (u32 max); only meaningful when the disk has less than 4 GiB free
    let n = g.len();
    g[n - 4..].copy_from_slice(&u32::MAX.to_le_bytes());
    match free_bytes(&d) {
        Some(f) if f < u32::MAX as u64 => {
            let e = inflate_in(member(g), &d).err().unwrap();
            assert_eq!(e.key, "err.file.diskFull");
            assert_eq!(left(&d), 0);
        }
        _ => {}
    }
    std::fs::remove_dir_all(&d).unwrap();
}

#[cfg(any(unix, windows))]
#[test]
fn the_room_is_measured_where_the_folder_will_be() {
    let to = std::env::temp_dir().join("mzlab-no-such-folder/yet");
    assert!(room(&to, 1).is_ok());
    assert!(room(Path::new("not-there-yet"), 1).is_ok());
    let e = room(&to, u64::MAX).unwrap_err();
    assert_eq!(e.key, "err.run.output");
}
