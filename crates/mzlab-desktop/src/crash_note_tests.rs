use super::*;

fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mzlab-crash-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn a_run_that_closes_leaves_no_note() {
    let d = folder("clean");
    let n = Notes::new(&d, "mzLab 9.9.9");
    n.start();
    n.running("1 flow run");
    n.closed();
    n.start();
    assert!(n.last().is_empty());
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_run_that_was_cut_is_told_once_with_its_version_and_job() {
    let d = folder("cut");
    let old = Notes::new(&d, "mzLab 9.9.8");
    old.start();
    old.running("1 flow run");
    let new = Notes::new(&d, "mzLab 9.9.9");
    new.start();
    new.closed();
    new.start();
    let all = new.last();
    assert_eq!(all.len(), 1);
    assert!(all[0].ends_with(" mzLab 9.9.8: the app did not close by itself, during 1 flow run"));
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn only_the_last_notes_stay() {
    let d = folder("many");
    let n = Notes::new(&d, "mzLab 9.9.9");
    for i in 0..9 {
        n.add(&format!("end {i}"), "");
    }
    let all = n.last();
    assert_eq!(all.len(), KEEP);
    assert!(all[0].ends_with("end 4") && all[KEEP - 1].ends_with("end 8"));
    fs::remove_dir_all(d).unwrap();
}

/// The text a real panic would leave.
fn text_of(f: impl FnOnce() + std::panic::UnwindSafe) -> String {
    let p = std::panic::catch_unwind(f).unwrap_err();
    panic_text(p.as_ref(), None)
}

#[test]
fn a_message_that_can_hold_a_name_or_a_value_is_left_out() {
    let (name, list) = ("Secret_Anna.raw", [1, 2, 3]);
    assert_eq!(
        text_of(move || panic!("no scan in /data/lab/{name}")),
        "the engine stopped at ?"
    );
    assert_eq!(
        text_of(move || {
            std::hint::black_box(Err::<(), _>(name)).unwrap();
        }),
        "the engine stopped at ?"
    );
    assert_eq!(
        text_of(|| panic!("the queue is empty")),
        "the engine stopped at ? (the queue is empty)"
    );
    let i = std::hint::black_box(7);
    assert_eq!(
        text_of(move || assert!(list[i] > 0)),
        "the engine stopped at ? (index out of bounds: the len is 3 but the index is 7)"
    );
}

#[test]
fn a_place_holds_no_folder_of_the_builder() {
    let p = |f| place(f);
    assert_eq!(
        p("crates/mzlab-core/src/a.rs"),
        "crates/mzlab-core/src/a.rs"
    );
    assert_eq!(
        p(r"D:\a\mzlab\crates\mzlab-core\src\a.rs"),
        "crates/mzlab-core/src/a.rs"
    );
    assert_eq!(
        p("/rustc/0123abcd/library/core/src/option.rs"),
        "library/core/src/option.rs"
    );
    assert_eq!(
        p("/home/x/.cargo/registry/src/index-1/zip-2.0.0/src/read/a.rs"),
        "zip-2.0.0/src/read/a.rs"
    );
    assert_eq!(p("/home/x/build.rs"), "build.rs");
}
