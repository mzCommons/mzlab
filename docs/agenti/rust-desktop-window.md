# Desktop app: manners of the window
Part of the desktop app (`docs/agenti/rust-desktop.md`). What the window does as a desktop program, beyond showing the page; the plan is the desktop study of 9 Dec 2026 (PR 4412) and its `APP-*` queue rows.

## No sleep during a long job (`src/awake.rs`, `src/awake_app.rs`)
- While `busy.rs` counts a job, the computer does not go to sleep by itself; the display may turn off. Windows `SetThreadExecutionState`, macOS `IOPMAssertionCreateWithName`, Linux (`src/awake_linux.rs`) the small program of the desktop (`gnome-session-inhibit`, `kde-inhibit`, else `systemd-inhibit`) around a command that ends when its input closes, so nothing stays after the app.
- A system that refuses leaves «refused» in the log, once per run of jobs, and the job goes on.
- Tests: `awake::tests`, `awake::os::tests` (Linux, made-up holders).

## Links to the outside (`src/links.rs`, glue in `src/startup.rs`)
- The window shows only the app. `links::decide(url)` is the one rule: `Stay` for the app's own addresses (`tauri:`, `mzlab:`, `ipc:`, `about:`, `blob:`, `data:`, and `http(s)` on `tauri.localhost`, `mzlab.localhost`, `ipc.localhost`, `localhost`); `Outside` for any other `http(s)` host and for `mailto:`; `Refuse` for every other scheme (`file:`, `javascript:`, a program's own protocol), for a URL with a space or a control character and for one without a host.
- `startup.rs` installs it twice on the window builder: `on_navigation` (a plain link or `location` change) and `on_new_window` (`target="_blank"`, `window.open`). `Outside` is handed to `links::open_outside` and the webview does nothing; `Refuse` is logged on stderr; a new window is always denied (the app has one window).
- `open_outside` starts the system's handler with the URL as ONE argument of a fixed command, never a shell line: `/usr/bin/open` (macOS), `rundll32.exe url.dll,FileProtocolHandler` (Windows), `xdg-open` (Linux; inside an AppImage the library variables the AppImage set are removed for that child). No plugin, no new dependency, no new permission for the page; the CSP is unchanged.
- Test hook: with `MZLAB_OPEN_LOG=<file>` the URL is appended to that file and no program starts.
- Before this, in the real Linux window (WebKitGTK) none of the three kinds of link opened anything: no browser, no new window (same test, binary of main).
- Tests: `links::tests` (own addresses, outside links, look-alike hosts, refused schemes); real window on Linux `crates/mzlab-desktop/tests/e2e_window.py` `check_links` (a `_blank` link and a `window.open` button clicked through WebDriver, since a scripted click is a blocked pop-up, and a scripted plain navigation: the three URLs reach the opener, the window stays on the app). macOS and Windows: see the next item.
- On macOS and Windows `tests/e2e_smoke.py` (in `desktop.yml`) has the page follow the three links with `MZLAB_OPEN_LOG` set and reads
  that they reached the opener while the page stayed the app (passed on a Mac, 21 December 2026). The test does not start the real
  opener: by hand, click "Report a problem" in the app and the browser opens.
- App-only: the site is a browser page and keeps its tabs; the CLI has no links.
