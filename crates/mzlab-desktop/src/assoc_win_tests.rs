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
    remove(&format!("{ext}\\OpenWithProgids"), OURS);
    for class in [OURS, OTHER] {
        remove(&format!("{CLASSES}{class}\\shell\\open\\command"), "");
        remove(&format!("{CLASSES}{class}\\DefaultIcon"), "");
        remove(&format!("{CLASSES}{class}"), "");
    }
    tell();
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

    // a type of another program
    let cmd = "C:\\windows\\notepad.exe \"%1\"";
    put(&format!("{CLASSES}{OTHER}\\shell\\open\\command"), "", cmd).unwrap();
    put(&key, "", OTHER).unwrap();
    tell();
    let was = seen_one(EXT, &exe);
    assert!(!was.ours && was.by.is_some(), "{was:?}");
    set_one(EXT, OURS, &exe, true).unwrap();
    tell();
    assert!(seen_one(EXT, &exe).ours);
    assert_eq!(get(&key, CHOICE).as_deref(), Some("1"));
    set_one(EXT, OURS, &exe, false).unwrap();
    assert_eq!(owner(), OTHER);
    clean();
}
