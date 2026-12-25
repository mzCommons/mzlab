//! `--in` with the run folder of a maker (`x.d`): the folder itself, or the folder that holds it, both name the input of the plan.

use std::path::Path;

use super::given;
use crate::flow_run_tests::{flow_run, p};

fn run_folder() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests_e2e/fixtures/bruker_pasef/x.d")
}

fn text(args: &[&str]) -> crate::Outcome {
    crate::execute(&args.iter().map(|x| x.to_string()).collect::<Vec<_>>())
}

#[test]
fn a_run_folder_is_found_by_its_own_name() {
    let d = run_folder();
    let above = d.parent().unwrap();
    assert_eq!(given(&d, "x.d"), Some(d.clone()));
    assert_eq!(given(above, "x.d"), Some(above.join("x.d")));
    assert_eq!(given(&d, "y.d"), None);
    let inside = d.join("analysis.tdf");
    assert_eq!(given(&inside, "analysis.tdf"), Some(inside.clone()));
    assert_eq!(given(&d, "analysis.tdf"), Some(inside));
    // a folder that is no run folder is only looked through
    assert_eq!(given(above, "bruker_pasef"), None);
    assert_eq!(given(&above.join("absent.d"), "absent.d"), None);
}

#[test]
fn flow_run_takes_the_run_folder_the_plan_was_made_from() {
    let dir = std::env::temp_dir().join(format!("mzlab_in_run_folder_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (d, out) = (run_folder(), dir.join("auto"));
    let made = text(&["flow", "auto", p(&d), "--out", p(&out)]);
    assert_eq!(made.code, 0, "{}", made.stderr);
    let (plan, samples) = (out.join("g1/mzflow.json"), out.join("g1/samples.json"));
    let ask =
        |place: &Path| flow_run(&[p(&plan), "--in", p(place), "--in", p(&samples), "--dry-run"]);
    let (itself, above) = (ask(&d), ask(d.parent().unwrap()));
    assert_eq!(itself.code, 0, "{}", itself.stderr);
    assert_eq!(itself.stdout, above.stdout);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_folder_of_runs_is_never_read_as_one_run() {
    let dir = std::env::temp_dir().join(format!("mzlab_folder_of_runs_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let put = |to: &str| {
        std::fs::create_dir_all(dir.join(to)).unwrap();
        for e in std::fs::read_dir(run_folder()).unwrap().flatten() {
            std::fs::copy(e.path(), dir.join(to).join(e.file_name())).unwrap();
        }
    };
    let info = |of: &str| text(&["file", "info", p(&dir.join(of))]);
    // one run a folder deep is still that run, also beside the companions of macOS
    put("one/x.d");
    std::fs::create_dir_all(dir.join("one/__MACOSX/x.d")).unwrap();
    assert_eq!(info("one").code, 0, "{}", info("one").stderr);
    // two runs in a plain folder, and in one with the name of a run (RAW-FOLDER-SET)
    for set in ["day", "day.d"] {
        put(&format!("{set}/a.d"));
        put(&format!("{set}/b.d"));
        let o = info(set);
        assert_eq!(o.code, 4, "{set}: {}", o.stderr);
        assert!(
            o.stderr.contains("(a.d, b.d)") && o.stderr.contains("err.file.folderOfRuns"),
            "{}",
            o.stderr
        );
        let out = dir.join(format!("out_{set}"));
        let o = text(&["file", "convert", p(&dir.join(set)), "--out", p(&out)]);
        assert_eq!(o.code, 0, "{}", o.stderr);
        assert!(out.join("a.mzML").is_file() && out.join("b.mzML").is_file());
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_companions_of_macos_do_not_change_a_run() {
    let dir = std::env::temp_dir().join(format!("mzlab_mac_companions_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let copy = dir.join("x.d");
    std::fs::create_dir_all(&copy).unwrap();
    for e in std::fs::read_dir(run_folder()).unwrap().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        std::fs::copy(e.path(), copy.join(&name)).unwrap();
        std::fs::write(copy.join(format!("._{name}")), [0, 5, 22, 7].repeat(1000)).unwrap();
    }
    let mzml = |from: &Path, to: &str| {
        let out = dir.join(to);
        let o = text(&["file", "convert", p(from), "--out", p(&out)]);
        assert_eq!(o.code, 0, "{}", o.stderr);
        std::fs::read(out.join("x.mzML")).unwrap()
    };
    assert!(mzml(&run_folder(), "clean") == mzml(&copy, "copied"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Every kind of run folder of `tests/data/folder_identity/members.json` on the disk, whole, against what the page sends of it: one SHA-256. The site and
/// the app send the same files (`tests/test_folder_identity.py`); the content of a file is its name in lower case.
#[test]
fn a_run_folder_has_the_identity_the_page_gives_it() {
    use mzlab_core::json::{self, Value};
    use mzlab_core::upload::{impronte, set_sha256, Fingerprint};
    let list =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/data/folder_identity/members.json");
    let doc = json::parse(&std::fs::read(list).unwrap()).unwrap();
    let dir = std::env::temp_dir().join(format!("mzlab_folder_identity_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for c in doc.arr() {
        let folder = c.get("folder").and_then(Value::str).unwrap();
        let names = |k: &str| c.get(k).map(|v| v.arr().iter().filter_map(Value::str));
        for n in names("listed").unwrap() {
            let at = dir.join(folder).join(n);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::fs::write(at, n.to_lowercase()).unwrap();
        }
        let sent = names("sent").or_else(|| names("run")).unwrap();
        let page: Vec<Fingerprint> = sent
            .map(|n| Fingerprint {
                name: format!("{folder}/{n}"),
                dim: n.len() as u64,
                sha256: mzlab_core::budget::sha256_hex(n.to_lowercase().as_bytes()),
                sha1: String::new(),
                probe: String::new(),
            })
            .collect();
        let whole = impronte(&mut super::file_set(&dir.join(folder)).unwrap()).unwrap();
        assert_eq!(set_sha256(&whole, 1), set_sha256(&page, 1), "{folder}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
