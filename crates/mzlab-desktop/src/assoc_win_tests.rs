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
    assert!(!log("off, a type of nobody").ours);

    // a type of another program: a file of this test, so that nothing depends on the programs of the machine
    let dir = tempfile::tempdir().unwrap();
    let other = dir.path().join("otherlab.exe");
    std::fs::copy(std::env::var_os("ComSpec").unwrap(), &other).unwrap();
    let list = format!("{key}\\OpenWithProgids");
    let cmd = format!("\"{}\" \"%1\"", other.display());
    put(&format!("{CLASSES}{OTHER}\\shell\\open\\command"), "", &cmd).unwrap();
    put(&key, "", OTHER).unwrap();
    log("only the default value");
    remove(&list, OURS);
    log("mzLab not in the list");
    put(&format!("{CLASSES}{OTHER}"), "", "check").unwrap();
    log("the class has a name");
    put(&list, OURS, "").unwrap();
    log("mzLab in the list again");
    put(&list, OTHER, "").unwrap();
    let was = log("both in the list");
    assert!(!was.ours && was.by.is_some(), "{was:?}");

    set_one(EXT, OURS, &exe, true).unwrap();
    assert!(log("turned on").ours);
    assert_eq!(get(&key, CHOICE).as_deref(), Some("1"));
    remove(&list, OTHER); // an old program may name itself only in the default value
    set_one(EXT, OURS, &exe, false).unwrap();
    assert_eq!(owner(), OTHER);
    let back = log("turned off");
    assert!(!back.ours && back.by.is_some(), "{back:?}");
    clean();
}
