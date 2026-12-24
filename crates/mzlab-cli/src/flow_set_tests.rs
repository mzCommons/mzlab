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
