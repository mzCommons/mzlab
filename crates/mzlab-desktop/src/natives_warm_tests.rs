//! The reader kept for the entry (`natives_warm.rs`). It leaves its file free to be written again, which Windows refuses while a map
//! is on it, and it is closed as soon as nobody is going to take it.
#![allow(clippy::unwrap_used)]
use super::Shelf;
use crate::idxbuild_nat::tests::thermo;
use std::path::PathBuf;
use std::time::Duration;

/// A shelf of the test alone, a `.raw` on the disk and its bytes.
struct Case {
    shelf: &'static Shelf,
    members: Vec<(String, PathBuf)>,
    bytes: Vec<u8>,
    dir: tempfile::TempDir,
}

impl Case {
    fn new() -> Case {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("w.raw");
        let bytes = thermo::Raw::tsq(63, 40).bytes();
        std::fs::write(&path, &bytes).unwrap();
        Case {
            shelf: Box::leak(Box::default()),
            members: vec![("w.raw".to_string(), path)],
            bytes,
            dir,
        }
    }

    fn start(&self) -> super::Build {
        self.shelf
            .start(self.members.clone(), crate::shape::Shape::default(), 0)
    }

    /// Waits up to 20 s for the warm source, with its reader open or not.
    fn wait(&self, open: bool) {
        let is = |_| {
            std::thread::sleep(Duration::from_millis(10));
            self.shelf.ready(&self.members) == Some(open)
        };
        assert!((0..2000).any(is), "no warm source, open {open}");
    }

    /// The reader is closed, the `guscio` stays, and the file can be written.
    fn closed(&self) {
        assert_eq!(self.shelf.ready(&self.members), Some(false));
        std::fs::write(&self.members[0].1, &self.bytes).unwrap();
    }
}

#[test]
fn the_entry_takes_the_reader_with_the_guscio() {
    let t = Case::new();
    let _build = t.start();
    t.wait(true);
    let (c, g, reader) = t
        .shelf
        .take(&t.members, crate::shape::Shape::default())
        .unwrap();
    let mut l = crate::natives::open(&t.members, Default::default()).unwrap();
    assert_eq!(c, 0);
    assert_eq!(*g, mzlab_core::readers_mzml::guscio(&mut *l, 0).unwrap());
    assert!(reader.is_some());
    assert!(
        t.shelf
            .take(&t.members, crate::shape::Shape::default())
            .is_none(),
        "taken twice"
    );
}

#[test]
fn a_build_that_fails_or_is_cancelled_closes_the_reader() {
    let t = Case::new();
    let build = t.start();
    t.wait(true);
    drop(build);
    t.closed();
    // the build ends before its reader is open
    let t = Case::new();
    drop(t.start());
    t.wait(false);
    t.closed();
}

#[test]
fn a_file_that_leaves_the_list_and_a_newer_build_close_the_reader() {
    let t = Case::new();
    let _build = t.start();
    t.wait(true);
    t.shelf.release();
    t.closed();
    let t = Case::new();
    let _build = t.start();
    t.wait(true);
    let other = vec![("no.raw".to_string(), t.dir.path().join("no.raw"))];
    let _newer = t.shelf.start(other, crate::shape::Shape::default(), 0);
    t.closed();
}

/// The waiting reader reads by position, the one a route opens through a map; its file can be written while it waits.
#[test]
fn a_reader_by_position_gives_the_same_guscio() {
    let t = Case::new();
    let _build = t.start();
    t.wait(true);
    std::fs::write(&t.members[0].1, &t.bytes).unwrap();
    let made = |way| {
        let mut l = super::Open::new(&t.members, Default::default(), way).unwrap();
        mzlab_core::readers_mzml::guscio(&mut *l.l.0, 0).unwrap()
    };
    assert_eq!(made(super::WAY), made(None));
}

#[test]
fn a_file_registered_again_forgets_what_was_made_of_it() {
    let t = Case::new();
    let _build = t.start();
    t.wait(true);
    t.shelf.forget(&t.members);
    assert_eq!(t.shelf.ready(&t.members), None);
    // while the thread is at work: what it leaves later is not taken
    let _build = t.start();
    t.shelf.forget(&t.members);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(t.shelf.ready(&t.members), None);
}
