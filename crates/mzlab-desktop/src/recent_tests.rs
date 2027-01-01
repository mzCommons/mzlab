use crate::recent::*;
use std::path::{Path, PathBuf};

fn p(s: &str) -> PathBuf {
    PathBuf::from(s)
}

#[test]
fn newest_first_and_the_same_path_is_moved_not_doubled() {
    let mut r = Recent::default();
    r.add(vec![p("/d/a.mzML")], Kind::File, 1);
    r.add(vec![p("/d/b.mzML")], Kind::File, 2);
    r.add(vec![p("/d/a.mzML")], Kind::File, 3);
    let v = r.view(&|_| true);
    assert_eq!(
        v.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(),
        ["a.mzML", "b.mzML"]
    );
    assert_eq!(v[0].opened, 3);
}

#[test]
fn at_most_twelve_the_oldest_falls_off() {
    let mut r = Recent::default();
    for i in 0..15 {
        r.add(vec![p(&format!("/d/f{i}.mzML"))], Kind::File, i);
    }
    assert_eq!(r.len(), CAP);
    let v = r.view(&|_| true);
    assert_eq!(v[0].name, "f14.mzML");
    assert_eq!(v[CAP - 1].name, "f3.mzML");
}

#[test]
fn a_group_is_one_entry_whatever_the_order() {
    let mut r = Recent::default();
    r.add(vec![p("/d/b.mzML"), p("/d/a.mzML")], Kind::File, 1);
    r.add(vec![p("/d/a.mzML"), p("/d/b.mzML")], Kind::File, 2);
    let v = r.view(&|_| true);
    assert_eq!(v.len(), 1);
    assert_eq!(
        (v[0].n, v[0].parent.as_str(), v[0].name.as_str()),
        (2, "d", "")
    );
    assert_eq!(v[0].folders, 1);
}

#[test]
fn a_group_from_several_folders_says_how_many() {
    let mut r = Recent::default();
    r.add(
        vec![p("/d/a.mzML"), p("/e/b.mzML"), p("/d/c.mzML")],
        Kind::File,
        1,
    );
    let v = r.view(&|_| true);
    assert_eq!((v[0].n, v[0].folders), (3, 2));
}

#[test]
fn a_missing_path_marks_the_entry() {
    let mut r = Recent::default();
    r.add(vec![p("/d/a.mzML"), p("/d/b.mzML")], Kind::File, 1);
    r.add(vec![p("/d/c.mzML")], Kind::File, 2);
    let v = r.view(&|x: &Path| x != Path::new("/d/b.mzML"));
    assert!(!v[0].missing && v[1].missing);
}

#[test]
fn clear_empties_and_the_file_survives_a_restart() {
    let dir = std::env::temp_dir().join(format!("mzlab-recent-{}", std::process::id()));
    let mut r = Recent::default();
    r.add(vec![p("/d/a.D")], Kind::Folder, 7);
    r.save(&dir).unwrap();
    let back = Recent::load(&dir);
    assert_eq!(back.paths(0).unwrap(), [p("/d/a.D")]);
    assert_eq!(back.view(&|_| true)[0].kind, Kind::Folder);
    r.clear();
    r.save(&dir).unwrap();
    assert!(Recent::load(&dir).is_empty());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_damaged_or_absent_file_is_an_empty_list() {
    let dir = std::env::temp_dir().join(format!("mzlab-recent-bad-{}", std::process::id()));
    assert!(Recent::load(&dir).is_empty());
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("recent.json"), b"{not json").unwrap();
    assert!(Recent::load(&dir).is_empty());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn identical_labels_in_the_same_second_keep_distinct_identities() {
    let mut r = Recent::default();
    let a = p("/a/data/run.mzML");
    let b = p("/b/data/run.mzML");
    r.add(vec![a.clone()], Kind::File, 1);
    r.add(vec![b.clone()], Kind::File, 1);
    let v = r.view(&|_| true);
    assert_ne!(v[0].token, v[1].token);
    let id = Some(v[1].token.as_str());
    assert_eq!(r.selected(1, id).unwrap(), std::slice::from_ref(&a));
    r.add(vec![a.clone()], Kind::File, 2);
    assert!(r.selected(1, id).is_none());
    assert_eq!(r.selected(0, id).unwrap(), &[a]);
    assert_eq!(r.selected(1, None).unwrap(), &[b]);
}

#[test]
fn native_menu_rejects_a_selection_after_the_list_moves() {
    let mut r = Recent::default();
    let a = p("/a/data/run.mzML");
    r.add(vec![a.clone()], Kind::File, 1);
    r.add(vec![p("/b/data/run.mzML")], Kind::File, 1);
    let id = r.view(&|_| true)[1].menu_id();
    let (i, token) = menu_selection(&id).unwrap();
    assert_eq!(
        r.selected(i, Some(token)).unwrap(),
        std::slice::from_ref(&a)
    );
    r.add(vec![a], Kind::File, 2);
    assert!(r.selected(i, Some(token)).is_none());
    assert!(menu_selection("recent.open.1").is_none());
    assert!(menu_selection("recent.clear").is_none());
}
