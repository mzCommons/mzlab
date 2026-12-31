//! The cache cap removes the least recently used entries and nothing that is not one.

use super::*;

fn entry(c: char, engine: &str) -> String {
    format!(
        "{}-{}-f7-e{engine}.mzidx",
        c.to_string().repeat(64),
        "0".repeat(12)
    )
}

fn put(dir: &Path, name: &str, bytes: usize, age_s: u64) -> PathBuf {
    let p = dir.join(name);
    std::fs::write(&p, vec![0u8; bytes]).unwrap();
    let f = std::fs::File::options().write(true).open(&p).unwrap();
    f.set_modified(SystemTime::now() - Duration::from_secs(age_s))
        .unwrap();
    p
}

#[test]
fn the_oldest_entries_go_first_and_other_files_stay() {
    let dir = std::env::temp_dir().join(format!("mzlab-cli-{}-trim", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join(entry('f', "0.0.1"))).unwrap();
    let day = 86_400;
    let old = put(&dir, &entry('a', "0.0.1"), 10, 3 * day);
    let old_sum = put(&dir, &format!("{}.sum", entry('a', "0.0.1")), 3, 3 * day);
    let old_side = put(
        &dir,
        &format!("{}.partial", entry('a', "0.0.1")),
        9,
        3 * day,
    );
    let mid = put(&dir, &entry('b', "0.0.2"), 10, 2 * day);
    let new = put(&dir, &entry('c', "0.0.2"), 10, day);
    let newest = put(&dir, &entry('d', "0.0.2"), 10, 0);
    // left behind by an entry that is gone: an old one goes, a young one may be being written
    let orphan = put(&dir, &format!("{}.sum", entry('e', "0.0.2")), 3, day);
    let writing = put(&dir, &format!("{}.sum", entry('9', "0.0.2")), 3, 0);
    // not ours, however old: the app's index, a note, a name that only looks alike
    let kept = [
        put(&dir, "sample.mzidx", 100, 9 * day),
        put(&dir, "sample.keep", 100, 9 * day),
        put(&dir, "notes.sum", 100, 9 * day),
        put(&dir, &format!("x{}", entry('a', "0.0.1")), 100, 9 * day),
    ];
    assert_eq!(trim(&dir, 25, &newest), (2, 20));
    for p in [&old, &old_sum, &old_side, &mid, &orphan] {
        assert!(!p.exists(), "{}", p.display());
    }
    for p in kept.iter().chain([&new, &newest, &writing]) {
        assert!(p.exists(), "{}", p.display());
    }
    assert!(dir.join(entry('f', "0.0.1")).is_dir());
    // the entry just kept stays even when it alone is over the cap
    assert_eq!(trim(&dir, 1, &newest), (1, 10));
    assert!(newest.exists() && !new.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_cap_is_4_gb_unless_the_variable_says_otherwise() {
    assert_eq!(cap_of(None), Ok(Some(4 << 30)));
    assert_eq!(cap_of(Some("".into())), Ok(Some(4 << 30)));
    assert_eq!(cap_of(Some("20".into())), Ok(Some(20 << 30)));
    assert_eq!(cap_of(Some("0".into())), Ok(None));
    assert!(cap_of(Some("4GB".into())).is_err());
}
