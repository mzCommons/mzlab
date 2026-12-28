//! Start check of the real window, for CI on Linux, Windows and macOS (no WebDriver reaches the WKWebView of macOS): with MZLAB_SMOKE=<report file>
//! the page is polled until its engine is up and the file given on the command line is open with its TIC drawn; the app then writes the report and
//! quits, 0 ok and 1 failed (a load failure shown for 10 s, or no success before MZLAB_SMOKE_TIMEOUT seconds, default 180). Driver: tests/e2e_smoke.py.
//! Without the variable nothing here runs and `smoke_report` does nothing.
//! With MZLAB_SMOKE_WEB=<http://127.0.0.1:port/> as well, the web part served there is first applied as an update (the real `update::apply`
//! path, then under trial), so the check runs on a new site in this binary: the gate of `pages.yml` before a site is published.
//! The report also carries `times` (not a gate): the page ready, the files open, and the wall time the engine was busy while they opened; `inner`,
//! the size of the page (the driver checks with it that the window comes back as `window.json` says); and `links`: with MZLAB_OPEN_LOG (`links.rs`,
//! the system opener then only writes the URL to that file) the page follows one outside link of each kind once the files are open.

use mzlab_desktop::opening::Pending;
use mzlab_desktop::update::{self, Http};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, WebviewWindow};

/// The same conditions as tests/e2e_window.py: engine ready, one file in the side list (plus the group's box) with nothing pending, its TIC drawn.
/// Called with `final = true` once the time is over, so the page reports its state instead of waiting.
const PROBE: &str = r#"(final => {
  if (window.__smoke) return;
  if (!window.__smokeErrs) {
    window.__smokeErrs = [];
    const note = m => { if (window.__smokeErrs.length < 12) window.__smokeErrs.push(String(m).slice(0, 200)); };
    addEventListener('error', e => note('error ' + (e.message || 'not loaded: ' + (e.target.src || e.target.href))), true);
    addEventListener('unhandledrejection', e => note('rejection ' + (e.reason && (e.reason.message || e.reason))));
    addEventListener('securitypolicyviolation', e => note('csp ' + e.violatedDirective + ' ' + e.blockedURI));
  }
  const ready = typeof E !== 'undefined' && typeof window.upload === 'function' && !!window.MZLAB_RUST && !!document.querySelector('#drop');
  const list = document.querySelector('#flst');
  if (ready && !window.__smokeReady) { window.__smokeReady = 1; window.__TAURI__.core.invoke('smoke_mark', {}); }
  const opened = ready && document.querySelectorAll('#flst input[type=checkbox]').length > FILES && E.pending.length === 0
    && !!document.querySelector('.pnl.chrom canvas') && !list.innerText.includes('%') && E.panels.some(q => q.type === 'chrom' && q._a && q._a.ymax > 0);
  const failed = window.qqFailed || null;
  if (failed) window.__smokeFail = window.__smokeFail || Date.now();
  if (!opened && !final && !(failed && Date.now() - window.__smokeFail > 10000)) return;
  // the three ways out of the page; the report then waits for the webview to hand them to the app
  if (LINKS && opened && !window.__smokeLinks) {
    window.__smokeLinks = Date.now();
    const a = Object.assign(document.createElement('a'), { href: 'https://example.org/mzlab-blank', target: '_blank' });
    document.body.append(a); a.click(); a.remove();
    window.open('https://example.org/mzlab-window');
    setTimeout(() => { location.href = 'https://example.org/mzlab-plain'; }, 300);
  }
  if (LINKS && !final && window.__smokeLinks && Date.now() - window.__smokeLinks < 2000) return;
  /*FLOW-RUN*/
  window.__smoke = 1;
  const state = { failed: failed && String(failed), ready, opened, rust: !!window.MZLAB_RUST, url: location.href, ms: Math.round(performance.now()),
    inner: [innerWidth, innerHeight], avail: [screen.availWidth, screen.availHeight], links: !!window.__smokeLinks,
    storage: !!(navigator.storage && navigator.storage.getDirectory), list: list ? list.innerText.slice(0, 300) : null,
    // why nothing opened: the page's hand-over of the files and what it saw (a failed check says where it stopped)
    page: { deskdef: typeof window.DESKDEF, tofile: typeof window.MZLAB_TOFILE, upload: typeof window.upload, resetting: !!window.QQ_RESETTING,
      readyState: document.readyState, files: ready ? document.querySelectorAll('#flst input[type=checkbox]').length : null, pending: ready ? E.pending.length : null, errors: window.__smokeErrs } };
  /*FLOW-STATE*/
  const send = () => window.__TAURI__.core.invoke('smoke_report', { ok: opened, state });
  if (opened && /Macintosh/.test(navigator.userAgent)) {/*MAC-LIGHTS*/}
  if (!opened || !/Windows/.test(navigator.userAgent)) { send(); return; }
  // Windows: the title bar drawn by the page against the window below it (caption_win.rs); each entry is what the driver compares
  (async () => {
    const root = document.documentElement, mx = document.getElementById('win-max');
    const ask = act => window.__TAURI__.core.invoke('smoke_caption', { act });
    const until = async f => { for (let i = 0; i < 40; i++) { if (f()) return true; await new Promise(r => setTimeout(r, 50)); } return false; };
    const page = () => { const r = mx.getBoundingClientRect(), k = devicePixelRatio; return [r.left, r.top, r.width, r.height].map(v => Math.round(v * k)); };
    const c = state.caption = { scale: devicePixelRatio };
    try {
      // files given from outside bring the question «Open your data files with mzLab?»: under a dialog the bar has no window on its button, so it is closed first
      c.closed = [...document.querySelectorAll('dialog[open]')].map(d => { d.close(); return d.id; });
      for (let i = 0; i < 40 && !(c.window && c.window.at); i++) { if (i) await new Promise(r => setTimeout(r, 50)); c.window = await ask('look'); }
      const r = mx.getBoundingClientRect(), t = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
      c.page = page(); c.under = t && (t.id || t.tagName);
      const was = mx.title;
      await ask('click'); c.clicked = await until(() => mx.title !== was);
      await new Promise(r => setTimeout(r, 300)); c.page2 = page(); c.window2 = await ask('look');
      await ask('click'); c.back = await until(() => mx.title === was);
      await ask('idle'); c.idle = await until(() => root.classList.contains('desk-idle'));
      await ask('active'); c.active = await until(() => !root.classList.contains('desk-idle'));
      c.menu = (await ask('menu')).menu;
    } catch (e) { c.error = String(e && e.message || e); }
    send();
  })();
})"#;

/// macOS: the window buttons against the header (`lights_mac.rs`), in the start that also follows the links.
const MAC_LIGHTS: &str = if cfg!(target_os = "macos") {
    include_str!("smoke_lights.js")
} else {
    ""
};

static DONE: AtomicBool = AtomicBool::new(false);
/// Start of the process (`clock`), the page's ready mark and the engine's busy time at that mark, for `times`.
static T0: OnceLock<Instant> = OnceLock::new();
static MARK: Mutex<Option<(f64, f64)>> = Mutex::new(None);
/// Wall time the engine was busy (at least one call inside): calls in flight, when the busy stretch began, the total of the finished stretches.
static BUSY: Mutex<(u32, Option<Instant>, f64)> = Mutex::new((0, None, 0.0));

/// Starts the clock of `times`: the first thing the setup of the app does (a few ms after the process starts).
pub fn clock() {
    let _ = T0.set(Instant::now());
}

/// Held for the length of one engine call (the protocol handler): the busy wall time is the time with at least one call inside.
pub struct Engine;

impl Engine {
    pub fn enter() -> Option<Engine> {
        report_file()?;
        let mut b = BUSY.lock().unwrap_or_else(|e| e.into_inner());
        if b.0 == 0 {
            b.1 = Some(Instant::now());
        }
        b.0 += 1;
        Some(Engine)
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        let mut b = BUSY.lock().unwrap_or_else(|e| e.into_inner());
        b.0 = b.0.saturating_sub(1);
        if b.0 == 0 {
            if let Some(t) = b.1.take() {
                b.2 += t.elapsed().as_secs_f64() * 1e3;
            }
        }
    }
}

/// Busy engine time so far in ms, counting a stretch still running.
fn busy_ms() -> f64 {
    let b = BUSY.lock().unwrap_or_else(|e| e.into_inner());
    b.2 + b.1.map_or(0.0, |t| t.elapsed().as_secs_f64() * 1e3)
}

fn since_start_ms() -> f64 {
    T0.get().map_or(0.0, |t| t.elapsed().as_secs_f64() * 1e3)
}

/// The page tells it is ready (its engine is up): the time from the start of the process and the engine's busy time so far.
#[tauri::command]
pub fn smoke_mark() {
    if report_file().is_some() {
        let mut m = MARK.lock().unwrap_or_else(|e| e.into_inner());
        if m.is_none() {
            *m = Some((since_start_ms(), busy_ms()));
        }
    }
}

/// Windows, start check only: what the button window of the title bar says once `act` was done to the real window (`caption_win.rs`).
#[tauri::command]
pub async fn smoke_caption(app: AppHandle, act: String) -> serde_json::Value {
    #[cfg(windows)]
    if report_file().is_some() {
        return super::caption_cmd::check(app, act).await;
    }
    let _ = (app, act);
    serde_json::Value::Null
}

/// How many files the check opens (`MZLAB_SMOKE_FILES`, default 1): the probe waits for that many in the side list.
fn files_wanted() -> usize {
    std::env::var("MZLAB_SMOKE_FILES")
        .ok()
        .and_then(|s| s.parse().ok())
        .filter(|n| *n >= 1)
        .unwrap_or(1)
}

/// ms: `ready` (process start to the page's engine up), `open` (from ready to every file open), `engine` (busy engine time inside `open`).
fn times() -> serde_json::Value {
    let (ready, busy0) = MARK
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .unwrap_or((0.0, 0.0));
    let r = |x: f64| (x * 10.0).round() / 10.0;
    serde_json::json!({
        "ready_ms": r(ready),
        "open_ms": r(since_start_ms() - ready),
        "engine_ms": r(busy_ms() - busy0),
    })
}
/// Version of the web part applied from MZLAB_SMOKE_WEB, for the report.
static WEB: OnceLock<String> = OnceLock::new();

/// MZLAB_SMOKE_WEB, only beside MZLAB_SMOKE and only on this computer (loopback over plain HTTP).
fn web_base() -> Option<String> {
    report_file()?;
    let b = std::env::var("MZLAB_SMOKE_WEB").ok()?;
    let local = ["http://127.0.0.1:", "http://localhost:"]
        .iter()
        .any(|p| b.starts_with(p));
    local.then(|| if b.ends_with('/') { b } else { b + "/" })
}

/// How many answers the check has held back so far (`lose`), for the report.
static LOST: AtomicU32 = AtomicU32::new(0);

/// `MZLAB_SMOKE_LOSE=<times>:<path>`, only beside MZLAB_SMOKE: the first `times` answers for that file of the page fail (`shim/start-again.js`).
pub fn lose(path: &str) -> bool {
    if report_file().is_none() {
        return false;
    }
    let v = std::env::var("MZLAB_SMOKE_LOSE").unwrap_or_default();
    match v.split_once(':') {
        Some((times, file)) if file == path => {
            let times = times.parse().unwrap_or(0);
            LOST.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| {
                (n < times).then_some(n + 1)
            })
            .is_ok()
        }
        _ => false,
    }
}

/// Before the window: applies the web part of MZLAB_SMOKE_WEB as an update; a failure is reported and the app quits with 1.
pub fn apply_web(app: &AppHandle) {
    clock();
    let Some(base) = web_base() else { return };
    let run = || -> Result<String, update::UpdateError> {
        let data = super::data_dir(app)?;
        let mut local = update::local_manifest(&data, &super::embedded_manifest(app))?;
        local.built = None; // the gate tries any site in any binary, an older one too
        let src = Http::with_base(&base);
        let remote = update::sign::fetch(&src)?;
        update::apply(&data, &local, &remote, super::NATIVE, &src, |_| {})?;
        Ok(remote.version)
    };
    match run() {
        Ok(v) => {
            let _ = WEB.set(v);
        }
        Err(e) => {
            let state = serde_json::json!({ "web_error": e.key, "detail": e.detail });
            // the event loop does not run yet: write the report and leave at once
            write_report(false, state);
            std::process::exit(1);
        }
    }
}

pub fn report_file() -> Option<PathBuf> {
    std::env::var_os("MZLAB_SMOKE")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// The probe for this run's number of files (the side list also holds the group's box).
fn probe() -> String {
    let links = std::env::var_os("MZLAB_OPEN_LOG").is_some();
    let flow = super::smoke_flow::on();
    PROBE
        .replace("FILES", &files_wanted().to_string())
        .replace("LINKS", &links.to_string())
        .replace("/*MAC-LIGHTS*/", if links { MAC_LIGHTS } else { "" })
        .replace(
            "/*FLOW-RUN*/",
            if flow { super::smoke_flow::RUN } else { "" },
        )
        .replace(
            "/*FLOW-STATE*/",
            if flow { super::smoke_flow::STATE } else { "" },
        )
}

/// Polls the page ten times a second (the times are read at that grain); a page that never answers is reported by the app itself.
pub fn start(win: &WebviewWindow) {
    if report_file().is_none() {
        return;
    }
    let secs = std::env::var("MZLAB_SMOKE_TIMEOUT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(180);
    let win = win.clone();
    std::thread::spawn(move || {
        let t0 = Instant::now();
        while t0.elapsed() < Duration::from_secs(secs) {
            let _ = win.eval(format!("{}(false)", probe()));
            std::thread::sleep(Duration::from_millis(100));
        }
        let _ = win.eval(format!("{}(true)", probe()));
        std::thread::sleep(Duration::from_secs(10));
        finish(
            win.app_handle(),
            false,
            serde_json::json!({ "failed": "the page never answered the probe" }),
        );
    });
}

/// The page's answer to the probe. In a Microsoft Store install the report also says what the update commands answer (tests/store_check.py).
#[tauri::command]
pub async fn smoke_report(app: AppHandle, ok: bool, mut state: serde_json::Value) {
    if report_file().is_some() {
        if mzlab_desktop::msstore::store_install() {
            state["updates"] = serde_json::json!([
                super::update_check(app.clone()).await,
                super::selfupdate_app::selfupdate_check(app.clone(), false, None).await
            ]);
        }
        finish(&app, ok, state);
    }
}

fn finish(app: &AppHandle, ok: bool, mut state: serde_json::Value) {
    if let Some(o) = state.as_object_mut() {
        o.insert("lost".into(), LOST.load(Ordering::SeqCst).into());
    }
    // the files still queued on this side: more than 0 means the page never took them (`take_opened`)
    if let (Some(o), Some(p)) = (state.as_object_mut(), app.try_state::<Pending>()) {
        o.insert("queued".into(), p.len().into());
    }
    if let (Some(o), Some(win)) = (state.as_object_mut(), app.get_webview_window("main"))
        && let Some(w) = crate::window_keep::check::look(&win)
    {
        o.insert("window".into(), w);
    }
    if write_report(ok, state) {
        app.exit(if ok { 0 } else { 1 });
    }
}

/// Writes the report once; false when it was already written (or there is no report file).
fn write_report(ok: bool, state: serde_json::Value) -> bool {
    let Some(path) = report_file() else {
        return false;
    };
    if DONE.swap(true, Ordering::SeqCst) {
        return false;
    }
    let body = serde_json::json!({ "ok": ok, "state": state, "web": WEB.get(), "times": times() });
    if let Err(e) = std::fs::write(&path, body.to_string()) {
        eprintln!(
            "mzlab: the smoke report {} could not be written: {e}",
            path.display()
        );
    }
    true
}
