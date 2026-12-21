//! The ways a file is read when its disk can go away (`mapped.rs`, `mapped_volume.rs`). On Windows a file on a removable disk or a share is read
//! by position or copied, never mapped; the same code runs on every system here, with the way forced. A real disk pulled out cannot be tested in a CI job.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;

use mzlab_core::idxread::ReadAt;
use mzlab_desktop::mapped::{Mapped, Way};
use mzlab_desktop::rpc::MapAt;

const SIZE: usize = 1 << 20;

fn data() -> Vec<u8> {
    (0..SIZE as u32)
        .map(|i| (i.wrapping_mul(2654435761) >> 13) as u8)
        .collect()
}

fn file(tag: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("mzlab-remote-{}-{tag}.bin", std::process::id()));
    let mut f = File::create(&p).unwrap();
    f.write_all(&data()).unwrap();
    f.sync_all().unwrap();
    p
}

fn gone(e: &mzlab_core::Error) -> bool {
    e.to_string().contains("err.file.gone")
}

#[test]
fn every_way_gives_the_same_bytes() {
    let p = file("same");
    let want = data();
    for way in [Way::Map, Way::Heap, Way::Reads] {
        let m = Arc::new(Mapped::open_way(&p, way).unwrap());
        assert_eq!(m.len(), SIZE as u64, "{way:?}");
        let mut at = MapAt(m.clone());
        for off in [0usize, 4095, SIZE / 2, SIZE - 64] {
            let mut buf = [0u8; 64];
            at.read_at(off as u64, &mut buf).unwrap();
            assert_eq!(&buf[..], &want[off..off + 64], "{way:?} at {off}");
        }
        let mut buf = [0u8; 64];
        assert!(
            at.read_at((SIZE - 63) as u64, &mut buf).is_err(),
            "{way:?}: past the end"
        );
        assert!(
            m.check().is_ok(),
            "{way:?}: a range error is not a lost file"
        );
        if way != Way::Reads {
            assert_eq!(m.bytes(), &want[..], "{way:?}");
        }
    }
    let _ = std::fs::remove_file(p);
}

#[test]
fn positioned_reads_see_a_file_that_shrank() {
    let (p, other) = (file("cut"), file("other"));
    let m = Arc::new(Mapped::open_way(&p, Way::Reads).unwrap());
    let ok = Arc::new(Mapped::open_way(&other, Way::Reads).unwrap());
    let mut at = MapAt(m.clone());
    let mut buf = [0u8; 64];
    at.read_at(0, &mut buf).unwrap();
    OpenOptions::new()
        .write(true)
        .open(&p)
        .unwrap()
        .set_len(4096)
        .unwrap();
    let e = at
        .read_at((SIZE - 64) as u64, &mut buf)
        .expect_err("past the new end");
    assert!(gone(&e), "{e}");
    // the damaged file stays refused, also where the bytes are still there
    assert!(gone(
        &at.read_at(0, &mut buf).expect_err("no longer trusted")
    ));
    assert!(m.check().is_err());
    // the other file is untouched
    MapAt(ok)
        .read_at((SIZE - 64) as u64, &mut buf)
        .expect("another file keeps working");
    let _ = (std::fs::remove_file(p), std::fs::remove_file(other));
}

#[test]
fn an_empty_file_opens_in_every_way() {
    let p = std::env::temp_dir().join(format!("mzlab-remote-{}-empty.bin", std::process::id()));
    File::create(&p).unwrap();
    for way in [Way::Map, Way::Heap, Way::Reads] {
        let m = Mapped::open_way(&p, way).unwrap();
        assert!(
            m.is_empty() && m.bytes().is_empty() && m.check().is_ok(),
            "{way:?}"
        );
    }
    let _ = std::fs::remove_file(p);
}
