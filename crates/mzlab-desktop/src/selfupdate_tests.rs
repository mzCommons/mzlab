//! Tests of the self-update safety net: copy, confirmation, return to the previous version, the watcher's decisions with a fake runner.

use super::*;
use std::process::Command;

fn setup(tmp: &Path) -> (PathBuf, Trial) {
    let dir = tmp.join("data").join(DIR);
    let unit = tmp.join("apps").join("mzlab.AppImage");
    fs::create_dir_all(unit.parent().unwrap()).unwrap();
    fs::write(&unit, b"old binary").unwrap();
    let backup = backup(&dir, &unit).unwrap();
    // the install replaces the unit with the new version
    fs::write(&unit, b"new binary").unwrap();
    let t = Trial {
        from: "1.0.0".into(),
        to: "1.1.0".into(),
        unit,
        backup,
        quit: false,
        staged: None,
    };
    begin(&dir, &t).unwrap();
    (dir, t)
}

/// A runner that starts a short shell command standing for the app; `confirm` = the new version confirms when started.
struct Fake {
    dir: PathBuf,
    confirm: bool,
    exit_at_once: bool,
    launched: Vec<Vec<u8>>,
    stopped: usize,
}

impl Runner for Fake {
    fn launch(&mut self, unit: &Path, _restored: bool) -> io::Result<Option<Child>> {
        self.launched.push(fs::read(unit)?);
        if self.confirm && self.launched.len() == 1 {
            confirm(&self.dir);
        }
        let cmd = if self.exit_at_once {
            "exit 3"
        } else {
            "sleep 30"
        };
        if cfg!(windows) {
            return Ok(None);
        }
        Command::new("sh").args(["-c", cmd]).spawn().map(Some)
    }
    fn stop(&mut self, child: Option<&mut Child>) {
        self.stopped += 1;
        if let Some(c) = child {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

#[test]
fn verdicts() {
    let s = Duration::from_secs;
    assert_eq!(verdict(false, false, s(1), s(5)), Verdict::Wait);
    assert_eq!(verdict(true, true, s(9), s(5)), Verdict::Keep);
    assert_eq!(verdict(false, true, s(1), s(5)), Verdict::Rollback);
    assert_eq!(verdict(false, false, s(5), s(5)), Verdict::Rollback);
}

#[test]
fn confirmed_update_is_kept_and_the_copy_removed() {
    let tmp = tempfile::tempdir().unwrap();
    let (dir, t) = setup(tmp.path());
    let mut run = Fake {
        dir: dir.clone(),
        confirm: true,
        exit_at_once: false,
        launched: vec![],
        stopped: 0,
    };
    let v = watch(
        &dir,
        &mut io::empty(),
        &mut run,
        Duration::from_secs(20),
        Duration::from_millis(20),
    )
    .unwrap();
    assert_eq!(v, Verdict::Keep);
    assert_eq!(run.launched, vec![b"new binary".to_vec()]);
    assert_eq!(fs::read(&t.unit).unwrap(), b"new binary");
    assert!(trial(&dir).is_none() && !dir.join(PREV).exists() && rolled(&dir).is_none());
    assert!(fs::read_to_string(dir.join(LOG))
        .unwrap()
        .contains("1.1.0 started"));
}

#[cfg(unix)]
#[test]
fn a_version_that_closes_at_once_is_replaced_by_the_previous_one() {
    let tmp = tempfile::tempdir().unwrap();
    let (dir, t) = setup(tmp.path());
    let mut run = Fake {
        dir: dir.clone(),
        confirm: false,
        exit_at_once: true,
        launched: vec![],
        stopped: 0,
    };
    let v = watch(
        &dir,
        &mut io::empty(),
        &mut run,
        Duration::from_secs(20),
        Duration::from_millis(20),
    )
    .unwrap();
    assert_eq!(v, Verdict::Rollback);
    assert_eq!(fs::read(&t.unit).unwrap(), b"old binary");
    assert_eq!(
        run.launched,
        vec![b"new binary".to_vec(), b"old binary".to_vec()]
    );
    assert_eq!(
        rolled(&dir),
        Some(Rolled {
            version: "1.1.0".into(),
            back_to: "1.0.0".into(),
            told: false
        })
    );
    assert!(trial(&dir).is_none());
    assert!(!tmp.path().join("apps").join("mzlab.AppImage.bad").exists());
    mark_told(&dir);
    assert!(rolled(&dir).unwrap().told);
}

#[test]
fn a_version_that_hangs_is_stopped_and_replaced() {
    let tmp = tempfile::tempdir().unwrap();
    let (dir, t) = setup(tmp.path());
    let mut run = Fake {
        dir: dir.clone(),
        confirm: false,
        exit_at_once: false,
        launched: vec![],
        stopped: 0,
    };
    let v = watch(
        &dir,
        &mut io::empty(),
        &mut run,
        Duration::from_millis(300),
        Duration::from_millis(20),
    )
    .unwrap();
    assert_eq!(v, Verdict::Rollback);
    assert_eq!(run.stopped, 1);
    assert_eq!(fs::read(&t.unit).unwrap(), b"old binary");
    assert!(fs::read_to_string(dir.join(LOG))
        .unwrap()
        .contains("did not start in time"));
}

#[test]
fn a_bundle_folder_is_copied_and_restored_whole() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join(DIR);
    let unit = tmp.path().join("mzlab.app");
    let bin = unit.join("Contents").join("MacOS");
    fs::create_dir_all(&bin).unwrap();
    fs::write(bin.join("mzlab"), b"old").unwrap();
    fs::write(unit.join("Contents").join("Info.plist"), b"plist 1").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink("MacOS/mzlab", unit.join("Contents").join("link")).unwrap();
    let backup = backup(&dir, &unit).unwrap();
    assert_eq!(
        program_in(&backup, "mzlab"),
        backup.join("Contents").join("MacOS").join("mzlab")
    );
    fs::remove_dir_all(&unit).unwrap();
    fs::create_dir_all(&bin).unwrap();
    fs::write(bin.join("mzlab"), b"new").unwrap();
    fs::write(bin.join("extra"), b"only in the new one").unwrap();
    let t = Trial {
        from: "1".into(),
        to: "2".into(),
        unit: unit.clone(),
        backup,
        quit: false,
        staged: None,
    };
    restore(&t).unwrap();
    assert_eq!(fs::read(bin.join("mzlab")).unwrap(), b"old");
    assert_eq!(
        fs::read(unit.join("Contents").join("Info.plist")).unwrap(),
        b"plist 1"
    );
    assert!(!bin.join("extra").exists());
    #[cfg(unix)]
    assert_eq!(
        fs::read_link(unit.join("Contents").join("link")).unwrap(),
        Path::new("MacOS/mzlab")
    );
}

#[test]
fn the_next_start_removes_a_copy_without_a_trial_only() {
    let tmp = tempfile::tempdir().unwrap();
    let (dir, t) = setup(tmp.path());
    sweep(&dir);
    assert!(
        t.backup.exists(),
        "a trial is open: the copy is the way back"
    );
    fs::remove_file(dir.join(TRIAL)).unwrap();
    sweep(&dir);
    assert!(!dir.join(PREV).exists());
}

#[test]
fn confirm_only_with_an_open_trial_and_once() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join(DIR);
    assert!(!confirm(&dir));
    let (dir, _) = setup(tmp.path());
    assert!(confirm(&dir));
    assert!(!confirm(&dir));
    abandon(&dir);
    assert!(trial(&dir).is_none() && !confirmed(&dir) && !dir.join(PREV).exists());
}

fn quit_trial(tmp: &Path) -> (PathBuf, Trial) {
    let (dir, mut t) = setup(tmp);
    t.quit = true;
    begin(&dir, &t).unwrap();
    (dir, t)
}

#[test]
fn a_trial_without_the_quit_field_reads_as_not_quit() {
    let old = br#"{"from":"1","to":"2","unit":"/u","backup":"/b"}"#;
    assert!(!serde_json::from_slice::<Trial>(old).unwrap().quit);
}

#[test]
fn only_an_install_at_close_is_guarded_and_once_per_start() {
    let tmp = tempfile::tempdir().unwrap();
    let (dir, _) = setup(tmp.path());
    assert!(
        guard_wanted(&dir).is_none(),
        "an install the user started has its own watcher"
    );
    assert!(!dir.join(GUARD).exists());
    let tmp = tempfile::tempdir().unwrap();
    let (dir, t) = quit_trial(tmp.path());
    assert_eq!(guard_wanted(&dir), Some(t), "the first thing of a start");
    assert!(
        guard_wanted(&dir).is_none(),
        "the call after the window exists finds the mark"
    );
    disarm_guard(&dir); // the guard did not start: the next request arms it again
    assert!(guard_wanted(&dir).is_some());
    let tmp = tempfile::tempdir().unwrap();
    assert!(
        guard_wanted(&tmp.path().join("none")).is_none(),
        "no trial, no guard"
    );
}

#[test]
fn the_guard_keeps_a_new_version_that_confirms_and_never_launches_it() {
    let tmp = tempfile::tempdir().unwrap();
    let (dir, t) = quit_trial(tmp.path());
    assert!(arm_guard(&dir) && !arm_guard(&dir), "one guard per start");
    let mut run = Fake {
        dir: dir.clone(),
        confirm: false,
        exit_at_once: false,
        launched: vec![],
        stopped: 0,
    };
    let mut ticks = 0;
    let mut alive = || {
        ticks += 1;
        if ticks == 3 {
            confirm(&dir);
        }
        true
    };
    let v = guard(
        &dir,
        &mut alive,
        &mut run,
        Duration::from_secs(20),
        Duration::from_millis(5),
    )
    .unwrap();
    assert_eq!(v, Verdict::Keep);
    assert!(
        run.launched.is_empty(),
        "the user started it, not the guard"
    );
    assert_eq!(fs::read(&t.unit).unwrap(), b"new binary");
    assert!(trial(&dir).is_none() && !dir.join(GUARD).exists());
}

#[cfg(unix)]
#[test]
fn the_guard_puts_the_previous_version_back_when_the_new_one_closes_unconfirmed() {
    let tmp = tempfile::tempdir().unwrap();
    let (dir, t) = quit_trial(tmp.path());
    let mut run = Fake {
        dir: dir.clone(),
        confirm: false,
        exit_at_once: false,
        launched: vec![],
        stopped: 0,
    };
    let mut gone = || false;
    let v = guard(
        &dir,
        &mut gone,
        &mut run,
        Duration::from_secs(20),
        Duration::from_millis(5),
    )
    .unwrap();
    assert_eq!(v, Verdict::Rollback);
    assert_eq!(fs::read(&t.unit).unwrap(), b"old binary");
    assert_eq!(run.launched, vec![b"old binary".to_vec()]);
    assert_eq!(run.stopped, 1);
    assert_eq!(rolled(&dir).unwrap().version, "1.1.0");
}

#[test]
fn the_guard_rolls_back_a_new_version_that_hangs() {
    let tmp = tempfile::tempdir().unwrap();
    let (dir, t) = quit_trial(tmp.path());
    let mut run = Fake {
        dir: dir.clone(),
        confirm: false,
        exit_at_once: false,
        launched: vec![],
        stopped: 0,
    };
    let mut up = || true;
    let v = guard(
        &dir,
        &mut up,
        &mut run,
        Duration::from_millis(60),
        Duration::from_millis(5),
    )
    .unwrap();
    assert_eq!(v, Verdict::Rollback);
    assert_eq!(fs::read(&t.unit).unwrap(), b"old binary");
}

/// A trial whose new program still lies beside the old one (the portable copy).
fn staged(tmp: &Path) -> (PathBuf, Trial) {
    let (dir, mut t) = setup(tmp);
    fs::write(&t.unit, b"old binary").unwrap();
    let new = t.unit.with_extension("new");
    fs::write(&new, b"new binary").unwrap();
    t.staged = Some(new);
    begin(&dir, &t).unwrap();
    (dir, t)
}

fn watch_staged(dir: &Path, confirm: bool) -> (Verdict, Fake) {
    let mut run = Fake {
        dir: dir.to_path_buf(),
        confirm,
        exit_at_once: false,
        launched: vec![],
        stopped: 0,
    };
    let v = watch(
        dir,
        &mut io::empty(),
        &mut run,
        Duration::from_millis(300),
        Duration::from_millis(20),
    );
    (v.unwrap(), run)
}

#[test]
fn a_staged_program_goes_in_place_once_the_old_one_has_ended() {
    let tmp = tempfile::tempdir().unwrap();
    let (dir, t) = staged(tmp.path());
    let (v, run) = watch_staged(&dir, true);
    assert_eq!(v, Verdict::Keep);
    assert_eq!(run.launched, vec![b"new binary".to_vec()]);
    assert!(!t.staged.unwrap().exists());
}

#[test]
fn a_staged_program_that_does_not_start_goes_back() {
    let tmp = tempfile::tempdir().unwrap();
    let (dir, t) = staged(tmp.path());
    assert_eq!(watch_staged(&dir, false).0, Verdict::Rollback);
    assert_eq!(fs::read(&t.unit).unwrap(), b"old binary");
}

#[test]
fn a_staged_program_that_cannot_go_in_place_starts_the_old_one() {
    let tmp = tempfile::tempdir().unwrap();
    let (dir, t) = staged(tmp.path());
    fs::remove_file(t.staged.as_ref().unwrap()).unwrap();
    let (v, run) = watch_staged(&dir, true);
    assert_eq!(v, Verdict::Rollback);
    assert_eq!(run.launched, vec![b"old binary".to_vec()]);
    assert_eq!(rolled(&dir).unwrap().version, "1.1.0");
    assert!(trial(&dir).is_none() && !dir.join(PREV).exists());
}

#[test]
fn a_version_is_tried_alone_only_once() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join(DIR);
    assert!(!tried(&dir, "1.1.0"));
    note_tried(&dir, "1.1.0");
    assert!(tried(&dir, "1.1.0") && !tried(&dir, "1.2.0"));
    let (dir, _) = setup(tmp.path());
    note_tried(&dir, "1.1.0");
    abandon(&dir);
    assert!(tried(&dir, "1.1.0"), "a failed install leaves the mark");
}

#[cfg(unix)]
#[test]
fn a_copy_that_fails_is_taken_away() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join(DIR);
    let unit = tmp.path().join("mzLab.app");
    fs::create_dir_all(&unit).unwrap();
    fs::write(unit.join("program"), b"old binary").unwrap();
    // a socket cannot be copied: the copy stops half way, as on a full disk
    let _socket = std::os::unix::net::UnixListener::bind(unit.join("socket")).unwrap();
    assert!(backup(&dir, &unit).is_err());
    assert!(!dir.join(PREV).exists());
}

#[test]
fn a_trial_that_cannot_be_written_leaves_no_copy_and_no_staged_program() {
    let tmp = tempfile::tempdir().unwrap();
    let (dir, mut t) = setup(tmp.path());
    let staged = tmp.path().join("apps").join("mzlab.AppImage.new");
    fs::write(&staged, b"new binary").unwrap();
    t.staged = Some(staged.clone());
    // a folder with something in it where the record goes
    fs::remove_file(dir.join(TRIAL)).unwrap();
    fs::create_dir_all(dir.join(TRIAL).join("x")).unwrap();
    assert!(begin(&dir, &t).is_err());
    assert!(!dir.join(PREV).exists());
    assert!(!staged.exists());
    assert!(!dir.join("trial.part").exists());
}
