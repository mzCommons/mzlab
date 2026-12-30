use crate::session_last::*;
use crate::zip_back::Zips;
use std::path::{Path, PathBuf};

fn p(s: &str) -> PathBuf {
    PathBuf::from(s)
}

fn tmp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mzlab-last-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

#[test]
fn a_run_with_files_becomes_the_last_session_in_order() {
    let d = tmp("order");
    Last::keep(&d, vec![p("/d/b.mzML"), p("/d/a.mzML")]).unwrap();
    assert_eq!(
        Last::load(&d).paths,
        [p("/d/b.mzML"), p("/d/a.mzML")],
        "the order of registration, not alphabetical"
    );
}

#[test]
fn an_empty_run_does_not_erase_the_last_session() {
    let d = tmp("empty");
    Last::keep(&d, vec![p("/d/a.mzML")]).unwrap();
    Last::keep(&d, vec![]).unwrap();
    assert_eq!(Last::load(&d).paths, [p("/d/a.mzML")]);
}

#[test]
fn a_new_run_with_files_replaces_it() {
    let d = tmp("replace");
    Last::keep(&d, vec![p("/d/a.mzML")]).unwrap();
    Last::keep(&d, vec![p("/d/c.mzML"), p("/d/d.mzML")]).unwrap();
    assert_eq!(Last::load(&d).paths, [p("/d/c.mzML"), p("/d/d.mzML")]);
}

#[test]
fn missing_files_are_counted_out_and_named() {
    let l = Last {
        paths: vec![p("/d/a.mzML"), p("/d/gone.mzML"), p("/d/c.mzML")],
    };
    let here = |q: &Path| !q.ends_with("gone.mzML");
    let v = l.view(&here);
    assert_eq!(
        (v.n, v.missing.as_slice()),
        (2, ["gone.mzML".to_string()].as_slice())
    );
    assert_eq!(v.names, ["a.mzML", "c.mzML"]);
    assert_eq!(l.present(&here), [p("/d/a.mzML"), p("/d/c.mzML")]);
}

#[test]
fn a_wiff_and_its_scan_are_one_file_on_the_start_page() {
    let l = Last {
        paths: vec![p("/d/a.wiff"), p("/d/a.wiff.scan"), p("/d/b.wiff.scan")],
    };
    let v = l.view(&|_| true);
    assert_eq!(v.names, ["a.wiff", "b.wiff.scan"]);
    assert_eq!(v.n, 2);
    assert_eq!(
        l.present(&|_| true).len(),
        3,
        "all three are registered again"
    );
}

#[test]
fn a_damaged_or_missing_file_is_an_empty_session() {
    let d = tmp("bad");
    assert!(Last::load(&d).paths.is_empty());
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("last-session.json"), b"{not json").unwrap();
    assert!(Last::load(&d).paths.is_empty());
}

#[test]
fn the_store_listing_gives_the_registration_order_without_the_app_own_files() {
    use crate::store::{Entry, Nat};
    let own = p("/data/files");
    let e = |path: &str, seq: u64, nat: Option<Nat>| {
        (
            path.to_string(),
            Entry {
                path: p(path),
                nat,
                size: 1,
                mtime: 1,
                seq,
            },
            false,
        )
    };
    let wiff = Nat {
        ds: "d".into(),
        c: 0,
        id: 0,
        shape: Default::default(),
        members: vec![
            ("x.wiff".into(), p("/d/x.wiff")),
            ("x.wiff.scan".into(), p("/d/x.wiff.scan")),
        ],
    };
    let got = paths_of(
        vec![
            e("/d/b.mzML", 3, None),
            e("/data/files/conv.mzML", 2, None),
            e("/d/x.wiff", 1, Some(wiff)),
            e("/d/b.mzML", 4, None),
        ],
        &own,
        &Zips::new(),
    );
    assert_eq!(got, [p("/d/x.wiff"), p("/d/x.wiff.scan"), p("/d/b.mzML")]);
}

fn entry(path: &str, seq: u64) -> crate::store::Entry {
    crate::store::Entry {
        path: p(path),
        nat: None,
        size: 1,
        mtime: 1,
        seq,
    }
}

fn nat_entry(members: &[(&str, &str)], seq: u64) -> crate::store::Entry {
    let members: Vec<(String, PathBuf)> =
        members.iter().map(|(n, q)| (n.to_string(), p(q))).collect();
    crate::store::Entry {
        path: members[0].1.clone(),
        nat: Some(crate::store::Nat {
            ds: "d".into(),
            c: 0,
            id: 1,
            shape: Default::default(),
            members,
        }),
        size: 1,
        mtime: 1,
        seq,
    }
}

#[test]
fn the_files_unpacked_from_a_zip_count_as_their_archive() {
    let temp = std::env::temp_dir();
    let folder = temp.join("mzlab-zip-123").join("1");
    let unknown = temp.join("mzlab-zip-123").join("2").join("c.mzML");
    let other = temp.join("elsewhere").join("b.mzML");
    let paths = [
        &folder.join("a.mzML"),
        &other,
        &folder.join("d.mzML"),
        &unknown,
    ];
    let list = || {
        let one = |(i, p): (usize, &&PathBuf)| {
            let e = entry(p.to_str().unwrap(), i as u64);
            (format!("f{i}"), e, false)
        };
        paths.iter().enumerate().map(one).collect::<Vec<_>>()
    };
    let zips = Zips::from([(folder.to_str().unwrap().into(), "/d/runs.zip".into())]);
    assert_eq!(
        paths_of(list(), Path::new("/own"), &zips),
        [p("/d/runs.zip"), other.clone()]
    );
    // the note is lost: as before, only what is on the disk of the user
    assert_eq!(paths_of(list(), Path::new("/own"), &Zips::new()), [other]);
}

#[test]
fn a_file_gone_before_quit_stays_in_the_snapshot_and_is_named_as_missing() {
    let list = vec![
        ("a".to_string(), entry("/d/gone.mzML", 1), false),
        ("b".to_string(), entry("/d/b.mzML", 2), false),
    ];
    let l = Last {
        paths: paths_of(list, Path::new("/own"), &Zips::new()),
    };
    let v = l.view(&|q: &Path| !q.ends_with("gone.mzML"));
    assert_eq!((v.n, v.missing), (1, vec!["gone.mzML".to_string()]));
}

#[test]
fn a_run_whose_files_are_all_gone_keeps_the_earlier_reopenable_session() {
    let d = tmp("keep-reopenable");
    Last::keep(&d, vec![p("/d/a.mzML"), p("/d/b.mzML")]).unwrap();
    let on_disk = |q: &Path| q.ends_with("a.mzML");
    // the new run holds only files that are gone: the earlier session stays
    Last::keep_reopenable(&d, vec![p("/e/gone.mzML")], &on_disk).unwrap();
    assert_eq!(Last::load(&d).paths, [p("/d/a.mzML"), p("/d/b.mzML")]);
    // a run with a file still there replaces it, as before
    Last::keep_reopenable(&d, vec![p("/d/a.mzML"), p("/e/gone.mzML")], &on_disk).unwrap();
    assert_eq!(Last::load(&d).paths, [p("/d/a.mzML"), p("/e/gone.mzML")]);
    // nothing reopenable before either: the new run is the session (its missing names are told)
    Last::keep_reopenable(&d, vec![p("/f/gone.mzML")], &|_: &Path| false).unwrap();
    assert_eq!(Last::load(&d).paths, [p("/f/gone.mzML")]);
}

#[test]
fn a_dataset_folder_is_kept_as_its_folder_once() {
    let a = nat_entry(
        &[
            ("x.D/AcqData/MSScan.bin", "/s/x.D/AcqData/MSScan.bin"),
            ("x.D/AcqData/MSPeak.bin", "/s/x.D/AcqData/MSPeak.bin"),
        ],
        1,
    );
    let b = nat_entry(
        &[("x.D/AcqData/MSScan.bin", "/s/x.D/AcqData/MSScan.bin")],
        2,
    );
    let list = vec![("a".to_string(), a, false), ("b".to_string(), b, false)];
    assert_eq!(
        paths_of(list, Path::new("/own"), &Zips::new()),
        [p("/s/x.D")]
    );
}

#[test]
fn a_dataset_of_plain_files_keeps_its_members() {
    let a = nat_entry(
        &[("r.wiff", "/s/r.wiff"), ("r.wiff.scan", "/s/r.wiff.scan")],
        1,
    );
    assert_eq!(
        paths_of(
            vec![("a".to_string(), a, false)],
            Path::new("/own"),
            &Zips::new()
        ),
        [p("/s/r.wiff"), p("/s/r.wiff.scan")]
    );
}

#[test]
fn forget_everything_forgets_the_last_session() {
    let d = tempfile::tempdir().unwrap();
    let st = crate::State::new();
    st.set_data_folder(d.path().join("app"));
    st.set_index_folder(d.path().join("idx")).unwrap();
    std::fs::create_dir_all(d.path().join("app")).unwrap();
    let kept = ["last-session.json"].map(|n| d.path().join("app").join(n));
    let write = || {
        for f in &kept {
            std::fs::write(f, "{}").unwrap();
        }
    };
    // «Files» (the reset of the loaded files only) keeps it
    write();
    st.rpc("lr_clear", &serde_json::json!({"scope": "files"}), &[])
        .unwrap();
    assert!(kept.iter().all(|f| f.exists()));
    st.rpc("lr_clear", &serde_json::json!({}), &[]).unwrap();
    assert!(!kept.iter().any(|f| f.exists()));
}

#[test]
fn closing_the_files_forgets_the_last_session() {
    let d = tempfile::tempdir().unwrap();
    let st = crate::State::new();
    st.set_data_folder(d.path().join("app"));
    st.set_index_folder(d.path().join("idx")).unwrap();
    std::fs::create_dir_all(d.path().join("app")).unwrap();
    let last = d.path().join("app/last-session.json");
    std::fs::write(&last, "{}").unwrap();
    st.forget_last().unwrap();
    assert!(!last.exists());
    st.forget_last().unwrap(); // nothing left to forget is not an error
}
