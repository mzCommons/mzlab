# Desktop app: the window opens filling the screen

Current state of how the app window is sized and placed (`crates/mzlab-desktop`). App only: no `.wasm` or CLI leg.

- **Code**: `crates/mzlab-desktop/src/window_state.rs` (pure rules and the file), `crates/mzlab-desktop/src/window_keep.rs`
  (screens, builder, listener), called from `startup.rs`.
- **File**: `window.json` in the data folder of the app: the normal rectangle in physical pixels, its scale, maximised, full screen.
  Its own file, not `config.json`, so a window move never races with a settings write. A damaged file counts as a first start.
- **Saved**: half a second after the first move or resize of a burst, at close, and at the exit of the app. A maximised, full-screen or minimised window keeps
  the normal rectangle it had; so does a rectangle that fills a whole work area (some systems report the size before the flag).
  A window that fills another screen moves the normal rectangle there.
- **Every start**: maximised (the whole work area, not full screen) on the screen that shows most of the normal rectangle, else the
  nearest one, at any resolution. Full screen only if it was closed in full screen (owner, 26 December 2026).
- **Under the maximised window**: the kept rectangle, at least 500 x 400 logical, at most the work area and all inside it; a changed
  scale keeps the logical size. First start: 80 % of the primary screen, at most 1400 x 900, centred.
- **After the build**: the builder takes logical numbers; a window that did not open on the planned screen (screens of different
  scale) is moved there and maximised again (`settle`).
- **Why own code** and not `tauri-plugin-window-state`: the plugin has no first-start rule and its restore is not a pure function
  that can be tested without a window; this is about 150 lines with no new dependency.
- **Tests**: `crates/mzlab-desktop/src/window_state_tests.rs` (first start, off-screen, too small, two screens, scale, full screen, file);
  `crates/mzlab-desktop/tests/e2e_window_state.py` in `desktop.yml` `build (Linux)`: real window under xvfb and openbox.
- **macOS and Windows**: `tests/e2e_smoke.py` starts the app twice and checks that the second window fills the screen although
  `window.json` holds a small one. Not checked there: a second screen and full screen.

## First frame colours
- The shim sends the page's computed background (`window_look`, after a change of `data-theme`/`data-tone`, of the system scheme, and at load); `window_look.rs` keeps it
  (`look.json`: rgb + dark by luminance) and `window_look_cmd.rs` applies it to the open window and to the next builder (`background_color`, `theme`).
  First start: no file, the window keeps its default. Tests: `window_look_tests.rs`, `crates/mzlab-desktop/tests/e2e_shim_look.py` (Chromium, fake Tauri). Real-window frames: not run.
