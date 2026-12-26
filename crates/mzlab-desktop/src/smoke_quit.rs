//! Check of the question about unsaved work, for CI on every system (tests/e2e_quit.py): with MZLAB_SMOKE_QUIT=<file> the page takes the state of a
//! notebook that no store accepted, and each step goes to the file, one per line: `armed` (`back` on a page that says it was lost and loaded again), then `asked` for every question, which the page answers
//! by itself: the first time «Cancel» (the app must stay), the second time «Don't save» (it must end). The quit itself comes from the driver.
//! With MZLAB_SMOKE_PANIC too the engine fails at once with a made-up path in its message: the app must end and leave a note without it (`crash_note.rs`).
//! Without the variable nothing here runs and `smoke_quit` does nothing.

use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;
use tauri::WebviewWindow;

const PROBE: &str = r#"(() => {
  const say = step => window.__TAURI__.core.invoke('smoke_quit', { step });
  if (window.__quit === undefined) {
    if (!window.MZLAB_RUST || !window.NBL || !document.querySelector('#drop')) return;
    window.__quit = 0;
    window.NBL.lost(JSON.stringify({ _t: 9e15 }));
    setTimeout(() => say(document.body.innerText.includes(I18N.t('view.back')) ? 'back' : 'armed'), 1000);
    return;
  }
  const box = document.getElementById('quit-areas');
  if (!box || box.dataset.seen) return;
  box.dataset.seen = 1;
  const b = box.querySelectorAll('.mm-act button');
  say('asked').then(() => setTimeout(() => b[window.__quit++ ? 1 : 2].click(), 500));
})()"#;

fn file() -> Option<PathBuf> {
    std::env::var_os("MZLAB_SMOKE_QUIT")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

pub fn start(win: &WebviewWindow) {
    let Some(out) = file() else { return };
    if std::env::var_os("MZLAB_SMOKE_PANIC").is_some() {
        std::thread::spawn(move || panic!("forced by the check: {}", out.display()));
        return;
    }
    let win = win.clone();
    std::thread::spawn(move || {
        while win.eval(PROBE).is_ok() {
            std::thread::sleep(Duration::from_millis(200));
        }
    });
}

/// A step of the check, from the page.
#[tauri::command]
pub fn smoke_quit(step: String) {
    let out = file().and_then(|p| {
        let mut o = std::fs::OpenOptions::new();
        o.create(true).append(true).open(p).ok()
    });
    if let Some(mut f) = out {
        let _ = writeln!(f, "{step}");
    }
}
