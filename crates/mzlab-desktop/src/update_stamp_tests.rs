//! Tests of the start-up stamp: an unchanged folder is not hashed again, a changed or damaged one is still checked before it is served.
use super::super::folder::write_check;
use super::*;
use std::time::{Duration, Instant};

fn make(data: &Path, big: u64) -> PathBuf {
    let web = data.join("web");
    fs::create_dir_all(web.join("static")).unwrap();
    let m = manifest(
        "1",
        "0.1.0",
        &[("index.html", INDEX.as_bytes()), ("static/a.js", b"ok")],
    );
    fs::write(web.join("index.html"), INDEX).unwrap();
    fs::write(web.join("static/a.js"), b"ok").unwrap();
    let f = fs::File::create(web.join("static/big.bin")).unwrap();
    f.set_len(big).unwrap();
    fs::write(web.join(MANIFEST), serde_json::to_vec(&m).unwrap()).unwrap();
    write_check(&web).unwrap();
    web
}

#[test]
fn a_large_unchanged_folder_is_not_hashed_at_start() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    let web = make(data, 256 << 20);
    let t = Instant::now();
    recover(data, "0.1.0");
    let first = t.elapsed();
    assert!(validate_web(&web) && data.join("web.stamp").exists());
    let t = Instant::now();
    recover(data, "0.1.0");
    let second = t.elapsed();
    // stated bound: a stat-only start stays under 1 s whatever the size of the files, and well under the hashing pass
    assert!(
        second < Duration::from_secs(1) && second < first,
        "{second:?} vs {first:?}"
    );
}

#[test]
fn a_change_in_size_or_a_newer_binary_is_checked_and_repaired_before_serving() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    let web = make(data, 1 << 20);
    recover(data, "0.1.0");
    assert!(web.is_dir());
    fs::write(web.join("static/a.js"), b"damaged").unwrap();
    recover(data, "0.1.0");
    assert!(!web.exists() && data.join("web.bad").is_dir() && !data.join("web.stamp").exists());
    let web = make(data, 1 << 20);
    recover(data, "0.1.0");
    recover(data, "0.0.9");
    assert!(!web.exists());
}

#[test]
fn a_same_size_same_time_edit_is_the_documented_blind_spot() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    let web = make(data, 1 << 20);
    recover(data, "0.1.0");
    let p = web.join("static/a.js");
    let t = fs::metadata(&p).unwrap().modified().unwrap();
    fs::write(&p, b"XX").unwrap();
    fs::File::options()
        .write(true)
        .open(&p)
        .unwrap()
        .set_modified(t)
        .unwrap();
    recover(data, "0.1.0");
    // the stamp matches, so the hash pass is skipped: this proves the skip, and shows what only a changed size or time can catch
    assert!(web.is_dir() && !validate_web(&web));
}

#[test]
fn a_folder_made_for_another_binary_is_set_aside_once() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    let web = make(data, 1);
    // first start of this binary: no web.base yet, the old folder goes
    recover_for(data, "0.1.0", b"embedded-1");
    assert!(!web.exists() && data.join("web.bad").is_dir());
    // an update of the page after that stays while the binary is the same
    let web = make(data, 1);
    recover_for(data, "0.1.0", b"embedded-1");
    assert!(validate_web(&web));
    // a different binary: set aside again
    recover_for(data, "0.1.0", b"embedded-2");
    assert!(!web.exists());
}

#[test]
fn a_page_saved_without_the_menu_script_goes_with_the_next_program() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    // what the program before the fix leaves after an update: its mark, and a downloaded page that loads the shim only
    recover_for(data, "0.1.0", b"embedded-old");
    let web = make(data, 1);
    let old = "<script src=\"static/desktop-shim.js\"></script>\n<script src=\"static/browser.js\"></script>";
    fs::write(web.join("index.html"), old).unwrap();
    write_check(&web).unwrap();
    recover_for(data, "0.1.0", b"embedded-old");
    assert!(web.is_dir() && data.join("web.stamp").exists());
    // the first start of the next program shows its own pages, stamp or not
    recover_for(data, "0.1.0", b"embedded-new");
    assert!(!web.exists() && !data.join("web.stamp").exists());
}

#[test]
fn an_update_under_trial_without_the_mark_is_kept() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    let web = make(data, 1);
    fs::write(data.join("trial.json"), b"{}").unwrap();
    recover_for(data, "0.1.0", b"embedded-1");
    assert!(validate_web(&web) && !data.join("web.bad").exists());
    // the mark is there now: another binary sets it aside even with the trial file left over
    recover_for(data, "0.1.0", b"embedded-2");
    assert!(!web.exists());
}
