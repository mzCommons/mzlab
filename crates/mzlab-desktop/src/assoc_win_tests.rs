//! The real registry of the user, with a type and classes of invented names, removed at the end.

use super::*;

const EXT: &str = "mzlabcheck";
const OURS: &str = "mzLabCheck.Data";
const OTHER: &str = "OtherLabCheck.Data";

fn clean() {
    let ext = format!("{CLASSES}.{EXT}");
    for name in ["", CHOICE, "mzLabCheck.Data_backup"] {
        remove(&ext, name);
    }
    for class in [OURS, OTHER] {
        remove(&format!("{ext}\\OpenWithProgids"), class);
        remove(&format!("{CLASSES}{class}\\shell\\open\\command"), "");
        remove(&format!("{CLASSES}{class}\\DefaultIcon"), "");
        remove(&format!("{CLASSES}{class}"), "");
    }
    tell();
}

/// What Windows answers after a change, straight to the log of the CI: no other machine of ours can tell its rules.
fn log(step: &str) -> Seen {
    use std::io::Write;
    tell();
    let seen = seen_one(EXT, &exe().unwrap());
    let raw = (
        ask(EXT, EXECUTABLE),
        ask(EXT, FRIENDLY_NAME),
        ask(EXT, 1).is_some(),
    );
    let _ = writeln!(std::io::stderr(), "assoc_win, {step}: {seen:?} {raw:?}");
    seen
}

#[test]
fn a_type_goes_to_mzlab_and_back_to_the_program_that_had_it() {
    clean();
    let (exe, key) = (exe().unwrap(), format!("{CLASSES}.{EXT}"));
    let owner = || get(&key, "").unwrap_or_default();
    assert!(!seen_one(EXT, &exe).ours, "a type of nobody");

    // a free type, on and off
    set_one(EXT, OURS, &exe, true).unwrap();
    tell();
    assert!(seen_one(EXT, &exe).ours);
    set_one(EXT, OURS, &exe, true).unwrap(); // twice: the backup must not become mzLab itself
    set_one(EXT, OURS, &exe, false).unwrap();
    assert_eq!(
        (owner(), get(&key, CHOICE)),
        (String::new(), Some("0".into()))
    );
    // every answer is logged before the first check of them: one run of the CI tells all
    let nobody = log("off, a type of nobody");

    // a type of another program: a file of this test, so that nothing depends on the programs of the machine
    let dir = tempfile::tempdir().unwrap();
    let other = dir.path().join("otherlab.exe");
    std::fs::copy(std::env::var_os("ComSpec").unwrap(), &other).unwrap();
    let list = format!("{key}\\OpenWithProgids");
    let cmd = format!("\"{}\" \"%1\"", other.display());
    put(&format!("{CLASSES}{OTHER}\\shell\\open\\command"), "", &cmd).unwrap();
    put(&key, "", OTHER).unwrap();
    let was = log("another program, only the default value");
    put(&format!("{CLASSES}{OTHER}"), "", "check").unwrap();
    log("the class has a name");
    put(&list, OURS, "").unwrap();
    let beside = log("mzLab in the list beside it, as the installer leaves it");
    put(&list, OTHER, "").unwrap();
    log("both in the list");
    set_one(EXT, OURS, &exe, true).unwrap();
    log("turned on over a program of the list: Windows may ask first");
    set_one(EXT, OURS, &exe, false).unwrap();
    remove(&list, OTHER);
    remove(&list, OURS);

    set_one(EXT, OURS, &exe, true).unwrap();
    let on = log("turned on");
    assert_eq!(get(&key, CHOICE).as_deref(), Some("1"));
    set_one(EXT, OURS, &exe, false).unwrap();
    assert_eq!(owner(), OTHER);
    let back = log("turned off");
    clean();
    assert!(!nobody.ours && on.ours, "{nobody:?} {on:?}");
    for s in [was, beside, back] {
        assert!(!s.ours && s.by.is_some(), "{s:?}");
    }
}
