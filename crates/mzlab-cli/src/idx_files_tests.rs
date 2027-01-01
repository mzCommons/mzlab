use std::path::{Path, PathBuf};

use super::super::{is_sound, sum_of};
use super::{alone, keep};
use crate::execute;

/// A folder of its own with one index of each of two copies of a file: one entry name, different bytes.
fn two_indexes(tag: &str) -> (PathBuf, Vec<PathBuf>) {
    let dir = std::env::temp_dir().join(format!("mzlab-cli-{}-lock-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let made = ["a", "b"].map(|n| {
        let f = dir.join(format!("{n}.mzML"));
        std::fs::write(&f, crate::tests::mzml(2.0)).unwrap();
        let cache = dir.join(format!("cache-{n}"));
        let words = ["file", "index", &path(&f), "--cache", &path(&cache)];
        let o = execute(&words.map(str::to_string));
        assert_eq!(o.code, 0, "{}", o.stderr);
        let mut all = std::fs::read_dir(cache).unwrap().map(|e| e.unwrap().path());
        all.find(|p| p.extension().is_some_and(|x| x == "mzidx"))
            .unwrap()
    });
    assert_eq!(made[0].file_name(), made[1].file_name());
    assert_ne!(
        std::fs::read(&made[0]).unwrap(),
        std::fs::read(&made[1]).unwrap()
    );
    (dir, made.to_vec())
}

fn path(p: &Path) -> String {
    p.display().to_string()
}

#[test]
fn two_writers_of_one_entry_leave_the_checksum_of_the_index_that_is_there() {
    let (dir, made) = two_indexes("writers");
    let (cache, entry) = (dir.join("c"), dir.join("c").join("one.mzidx"));
    std::fs::create_dir_all(&cache).unwrap();
    for turn in 0..400 {
        std::thread::scope(|s| {
            for idx in &made {
                s.spawn(|| keep(&cache, idx, &entry, Some("{}")));
            }
        });
        assert!(is_sound(&entry), "turn {turn}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_reader_that_finds_an_entry_unfinished_waits_for_its_writer() {
    let (dir, _) = two_indexes("reader");
    let (cache, file) = (dir.join("cache-a"), path(&dir.join("a.mzML")));
    let words = ["file", "items", &file, "--cache", &path(&cache)].map(str::to_string);
    let entry = std::fs::read_dir(&cache)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.extension().is_some_and(|x| x == "mzidx"))
        .unwrap();
    let whole = std::fs::read(sum_of(&entry)).unwrap();
    let o = std::thread::scope(|s| {
        // the writer: its checksum is in place and its index is not yet, until it lets go
        let reader = alone(&cache, || {
            std::fs::write(sum_of(&entry), "not yet").unwrap();
            let reader = s.spawn(|| execute(&words));
            std::thread::sleep(std::time::Duration::from_millis(500));
            std::fs::write(sum_of(&entry), &whole).unwrap();
            reader
        });
        reader.join().unwrap()
    });
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(o.stderr.contains("index reused"), "{}", o.stderr);
    assert!(!o.stderr.contains("warn.cache"), "{}", o.stderr);
    let _ = std::fs::remove_dir_all(&dir);
}
