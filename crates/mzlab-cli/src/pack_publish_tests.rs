//! Fail after at least one rename, then check every old byte and the old
//! manifest. Temporary names belonging to another writer are never ours.

use super::*;
use mzlab_core::pack_read::{self, PartSource, PartState};
use std::io::{Cursor, Read};

fn write(dir: &Path, size: usize, force: bool) -> Result<(), Error> {
    let mut sink = DirSink::new(dir.into(), "pack".into());
    let opts = pack::Options {
        name: "pack".into(),
        part_size: 1024,
        zip64_at: mzlab_core::zipstream::ZIP64_AT,
    };
    let files = [("sample.txt".into(), size as u64)];
    let doc = pack::pack(
        &files,
        &mut |_| Ok(Box::new(Cursor::new(vec![b'x'; size]))),
        &mut sink,
        &opts,
    )?;
    sink.finish()?;
    sink.commit(
        &dir.join("pack.pack.json"),
        &pack::manifest_json(&doc),
        force,
        &mut String::new(),
    )
}

struct Parts<'a>(&'a Path);

impl PartSource for Parts<'_> {
    fn size(&mut self, i: usize) -> Result<Option<u64>, Error> {
        Ok(Some(
            fs::metadata(self.0.join(pack::part_name("pack", i)))
                .unwrap()
                .len(),
        ))
    }

    fn open(&mut self, i: usize, from: u64) -> Result<Box<dyn Read>, Error> {
        assert_eq!(from, 0);
        Ok(Box::new(
            File::open(self.0.join(pack::part_name("pack", i))).unwrap(),
        ))
    }
}

fn verify(dir: &Path) {
    let doc = pack::parse_manifest(&fs::read(dir.join("pack.pack.json")).unwrap()).unwrap();
    let states = pack_read::verify_parts(&doc, &mut Parts(dir), &mut |_, _| {}).unwrap();
    assert_eq!(states, vec![PartState::Ok; doc.parts.len()]);
}

#[test]
fn second_part_conflict_preserves_the_previous_pack_and_the_directory() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path();
    write(out, 1, false).unwrap();
    verify(out);
    let manifest = fs::read(out.join("pack.pack.json")).unwrap();
    let part = fs::read(out.join("pack.part0001")).unwrap();
    let conflict = out.join("pack.part0002");
    fs::create_dir(&conflict).unwrap();
    fs::write(conflict.join("keep"), b"mine").unwrap();
    assert_eq!(write(out, 1900, true).unwrap_err().key, "err.run.output");
    assert_eq!(fs::read(out.join("pack.pack.json")).unwrap(), manifest);
    assert_eq!(fs::read(out.join("pack.part0001")).unwrap(), part);
    assert_eq!(fs::read(conflict.join("keep")).unwrap(), b"mine");
    assert_eq!(fs::read_dir(out).unwrap().count(), 3);
    verify(out);
}

#[test]
fn manifest_conflict_restores_replaced_parts_and_removes_new_ones() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path();
    fs::write(out.join("pack.part0001"), b"original").unwrap();
    fs::create_dir(out.join("pack.pack.json")).unwrap();
    assert_eq!(write(out, 1900, true).unwrap_err().key, "err.run.output");
    assert_eq!(fs::read(out.join("pack.part0001")).unwrap(), b"original");
    assert!(out.join("pack.pack.json").is_dir());
    assert_eq!(fs::read_dir(out).unwrap().count(), 2);
}

#[test]
fn missing_staged_manifest_restores_even_the_last_backup() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path();
    write(out, 1, false).unwrap();
    let saved = tempfile::tempdir_in(out).unwrap();
    let mut sink = DirSink::new(out.into(), "pack".into());
    sink.put(0, b"new").unwrap();
    sink.finish().unwrap();
    let tmp = out.join("staged");
    drop(sink.stage(tmp.clone(), out.join("pack.pack.json")).unwrap());
    fs::remove_file(tmp).unwrap();
    assert!(sink.install_all(saved.path(), true).is_err());
    assert_eq!(fs::read_dir(saved.path()).unwrap().count(), 0);
    verify(out);
}

#[test]
fn use_only_exclusively_created_temporary_files_and_backups() {
    for name in [
        ".pack.part0001.mzpack-tmp",
        ".pack.part0002.mzpack-tmp",
        ".pack.pack.json.tmp",
        ".pack.mzpack-backup",
    ] {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path();
        let other = out.join(name);
        fs::write(&other, b"mine").unwrap();
        for force in [false, true] {
            assert_eq!(write(out, 1900, force).unwrap_err().key, "err.run.output");
            assert_eq!(fs::read(&other).unwrap(), b"mine");
            assert_eq!(fs::read_dir(out).unwrap().count(), 1);
        }
    }
}

#[test]
fn successful_replacement_leaves_only_the_new_pack() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path();
    write(out, 1, false).unwrap();
    write(out, 1900, true).unwrap();
    verify(out);
    assert_eq!(fs::read_dir(out).unwrap().count(), 3);
}

#[test]
fn a_new_writer_can_reuse_a_published_temporary_name() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path();
    let mut sink = DirSink::new(out.into(), "pack".into());
    sink.put(0, b"part").unwrap();
    sink.finish().unwrap();
    sink.commit(
        &out.join("pack.pack.json"),
        "manifest",
        false,
        &mut String::new(),
    )
    .unwrap();
    let reused = out.join(".pack.part0001.mzpack-tmp");
    fs::write(&reused, b"next").unwrap();
    drop(sink);
    assert_eq!(fs::read(reused).unwrap(), b"next");
}
