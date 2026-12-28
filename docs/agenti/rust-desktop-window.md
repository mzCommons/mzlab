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

## Notes about a crash (`src/crash_note.rs`)
- An end by an error leaves a line in `crash.txt` of the settings folder (the last 5): a panic (`panic_exit.rs`), a page process that ended or never got its files (`view_lost_app.rs`), and a run that did not close by itself, told by the file `running` that the next start finds (out of memory, a kill, a power cut: no hook sees them). Every way out that is not `RunEvent::Exit` calls `crash_note::closed()` first.
- A line holds time, versions, kind of the running jobs and the place in the code. Of a panic message only a text fixed in the code or a wrong index stays: a message built while running can hold a name or a value.
- The command `crash_notes` gives them to the page: field `crashes` of «Report a bug» and of the error report, for 30 days, to untick like the others. Nothing is sent by itself and nothing is said at the next start. The site and the CLI have no such note: a page has no process of its own to lose, a panic of the CLI is on its stderr.
- Tests: `crash_note::tests`, `tests/test_bug_report.py`, `tests/e2e_quit.py` (page killed and engine failed in the real app, every system).
