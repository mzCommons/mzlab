//! The self-update driven by the app itself, for the installed app on CI (tests/e2e_selfupdate.py): no WebDriver reaches the window of macOS.
//! Works only with the local test endpoint of the updater (plain http on 127.0.0.1) and does what the page does on a click: the check, then
//! `install` («Install and relaunch»), `close` (the background download, then the window closes and `selfupdate_quit` installs), `alone` (only the check: the
//! page relaunches by itself, no file being open), `builds` (as `alone`, with «Test builds» turned on in the page) or `held` (a file is open: a minute and a half with no relaunch; then the test asks the app to quit, from outside as the system does).
//! The signature is checked as always. The answers go one per line to the file of MZLAB_SELFUPDATE_TEST_RUN; a start that finds the file does
//! nothing, so the new version, which inherits the variables, does not install itself again.

use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use super::selfupdate_app as app_update;
use tauri::{AppHandle, WebviewWindow};

const RUN: &str = "MZLAB_SELFUPDATE_TEST_RUN";
const ACT: &str = "MZLAB_SELFUPDATE_TEST_ACT";

static READY: AtomicBool = AtomicBool::new(false);

/// The page's engine is up (`selfupdate_ok`).
pub fn ready() {
    READY.store(true, Ordering::SeqCst);
}

fn answers() -> Option<PathBuf> {
    let local =
        std::env::var(app_update::TEST_ENDPOINT).is_ok_and(|u| u.starts_with("http://127.0.0.1:"));
    let file = std::env::var_os(RUN).map(PathBuf::from)?;
    (local && !file.exists()).then_some(file)
}

pub fn start(app: &AppHandle, win: &WebviewWindow) {
    let Some(file) = answers() else { return };
    let act = std::env::var(ACT).unwrap_or_default();
    let builds = act == "builds";
    let (app, win) = (app.clone(), win.clone());
    std::thread::spawn(move || {
        for _ in 0..180 {
            if READY.load(Ordering::SeqCst) {
                break;
            }
            let _ = win.eval(app_update::ASK_READY);
            // off too: on Windows the cases share the storage of the page, and a switch left on by `builds` changes the version offered to the next one
            let _ = win.eval(format!(
                "try {{ localStorage.setItem('mzlab.build.on', '{}'); }} catch (_) {{}}",
                u8::from(builds)
            ));
            std::thread::sleep(Duration::from_secs(1));
        }
        let say = |line: &str| {
            let f = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&file);
            if let Ok(mut f) = f {
                let _ = writeln!(f, "{line}");
            }
        };
        use tauri::async_runtime::block_on;
        let on = builds.then_some(true);
        say(&block_on(app_update::selfupdate_check(
            app.clone(),
            false,
            on,
        )));
        if act == "alone" || builds {
            return;
        }
        if act == "install" || act.is_empty() {
            say(&block_on(app_update::selfupdate_install(app)));
            return;
        }
        // the page asks for the same download at its start: wait for that one, then find the kept file
        let kept = loop {
            let r = block_on(app_update::selfupdate_prefetch(app.clone()));
            if !r.contains("\"busy\"") {
                break r;
            }
            std::thread::sleep(Duration::from_millis(500));
        };
        say(&kept);
        if act == "held" {
            std::thread::sleep(Duration::from_secs(90));
            say(r#"{"status":"still open"}"#);
            return;
        }
        let _ = win.close();
    });
}
