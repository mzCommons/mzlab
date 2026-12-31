use super::Registry;

#[test]
fn only_noted_files_and_empty_folders_go() {
    let dir = std::env::temp_dir().join(format!("mzlab-partial-{}", std::process::id()));
    let (empty, full) = (dir.join("empty"), dir.join("full"));
    std::fs::create_dir_all(&empty).unwrap();
    std::fs::create_dir_all(&full).unwrap();
    let (part, done, kept) = (dir.join("a.part"), dir.join("a.mzML"), full.join("backup"));
    for p in [&part, &done, &kept] {
        std::fs::write(p, b"x").unwrap();
    }
    let r = Registry::new();
    for p in [&part, &empty, &full, &dir.join("gone.part")] {
        r.state().note(p);
    }
    r.remove_all();
    assert!(!part.exists() && !empty.exists());
    assert!(done.is_file() && kept.is_file());
    assert!(r.state().closed);
    std::fs::remove_dir_all(&dir).unwrap();
}
