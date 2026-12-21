# Desktop app: the window opens as it was closed

Current state of how the app window is sized and placed (`crates/mzlab-desktop`). App only: no `.wasm` or CLI leg.

- **Code**: `crates/mzlab-desktop/src/window_state.rs` (pure rules and the file), `crates/mzlab-desktop/src/window_keep.rs`
  (screens, builder, listener), called from `startup.rs`.
- **File**: `window.json` in the data folder of the app: the normal rectangle in physical pixels, its scale, maximised, full screen.
  Its own file, not `config.json`, so a window move never races with a settings write. A damaged file counts as a first start.
- **Saved**: half a second after the first move or resize of a burst, at close, and at the exit of the app. A maximised, full-screen or minimised window keeps
  the normal rectangle it had; so does a rectangle that fills a whole work area (some systems report the size before the flag).
- **First start**: maximised (fills the screen, not full screen). Underneath, for when it is restored: 80 % of the work area of the
  primary screen, at most 1400 x 900 logical, never under 500 x 400 unless the screen is smaller, centred.
- **Restore**: the screen that shows most of the rectangle, else the nearest one. The size is at least 500 x 400 logical and at most
  the work area; a changed scale keeps the logical size. The place is kept unless under 120 x 40 logical px of the top strip are on
  a screen: then the window is moved just inside the work area. Maximised and full screen come back as states.
- **After the build**: the builder takes logical numbers; if a restored normal window did not land on the planned physical rectangle
  (screens of different scale), it is put there once (`settle`).
- **Why own code** and not `tauri-plugin-window-state`: the plugin has no first-start rule and its restore is not a pure function
  that can be tested without a window; this is about 150 lines with no new dependency.
- **Tests**: `crates/mzlab-desktop/src/window_state_tests.rs` (first start, off-screen, too small, two screens, scale, states, file);
  `crates/mzlab-desktop/tests/e2e_window_state.py` in `desktop.yml` `build (Linux)`: real window under xvfb and openbox, first start,
  resize and reopen, maximised and reopen, a kept place on no screen.
- **macOS and Windows**: `tests/e2e_smoke.py` starts the app twice and checks that a normal window written in `window.json` comes back
  with its size (passed on a Mac, 21 December 2026). Not checked there: the place, maximised and full screen; the traffic-light position
  and the page's maximise icon are set by the code that was there before and read the state at start.

## First frame colours
- The shim sends the page's computed background (`window_look`, after a change of `data-theme`/`data-tone`, of the system scheme, and at load); `window_look.rs` keeps it
  (`look.json`: rgb + dark by luminance) and `window_look_cmd.rs` applies it to the open window and to the next builder (`background_color`, `theme`).
  First start: no file, the window keeps its default. Tests: `window_look_tests.rs`, `crates/mzlab-desktop/tests/e2e_shim_look.py` (Chromium, fake Tauri). Real-window frames: not run.
