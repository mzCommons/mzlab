# Desktop app on Windows: the title bar drawn by the page
The window has no system bar (`decorations(false)`, `src/startup.rs`): the page's header is the title bar and draws the window buttons (`shim/desktop-shim.js`, `#win-ctl`). This file is what makes that bar answer like the system's. macOS keeps its traffic lights and Linux the drawn buttons without these manners. App only: the site has no window and the CLI has no bar.

## Snap Layouts (`src/caption_win.rs`)
- Windows 11 opens the Snap Layouts when the hit test (`WM_NCHITTEST`) of the window under the pointer answers `HTMAXBUTTON`. The web view is a child window and takes the mouse, so the main window is never asked. A child window without pixels (`WS_EX_LAYERED | WS_EX_NOREDIRECTIONBITMAP`, as in Windows Terminal) therefore sits on the maximise button, above the web view.
- Windows refuses a layered child window (`CreateWindowExW` fails) unless the manifest of the program names Windows 8 or later: `windows/app.manifest`, set in `build.rs`. Wine does not refuse it, so only a real Windows proves this.
- The page says where the button is, in physical pixels (`caption_place`, `shim/caption.js`): at the start, at every resize, zoom or display scale, when the header moves. `null` takes the window off: full screen, or a dialog over the header (the element at the centre of the button is not the button). While the window is resized the distance from the right edge is kept until the page speaks again, and the button window goes back on top, because Tauri's own strip for the top resize edge goes to the top at every size.
- The first pixels at the top of a window that is not maximised answer `HTTRANSPARENT`: they resize the window, over the button too.
- Hover, press, leave and click reach the page as the event `caption` (`over`, `down`, `out`, `click`). The page adds `.hot` and `.press` to the button, because `:hover` never fires under the button window, and runs the button's own click.

## System menu and inactive look
- Right click on free space of the header (`freeSpace`, `shim/header-drag.js`) or Alt+Space: `caption_menu`. The menu is the window's own (`GetSystemMenu`), with the entries that apply now, and its choice goes back as `WM_SYSCOMMAND`. It opens from a posted message: its loop must not run inside a call of the web view.
- `WM_NCACTIVATE` gives `active` and `idle`; `html.desk-idle` dims the controls of the bar to 60 %. Not in forced colours and not in the app's high contrast: there the window buttons only turn to `GrayText`.
- Buttons 46 x 32 px with the system glyphs (E921, E922, E923, E8BB) of Segoe Fluent Icons (11) or Segoe MDL2 Assets (10).
- Shadow, rounded corners and resize edges come from Tauri: the window keeps `WS_THICKFRAME`, `WS_MAXIMIZEBOX` and the undecorated shadow.

## Checks
- `tests/e2e_shim_titlebar.py` (Chromium, 100, 150 and 200 %): place, dialog, full screen, hover, click, menu request, dimming.
- `tests/e2e_smoke.py` `check_caption` (real window, Windows job of `desktop.yml`): the button window is on the page's button before and after a click on it, answers `HTMAXBUTTON`, the bar dims, the system menu opens. The files of the check bring the question «Open your data files with mzLab?»; the check closes it first, because a dialog takes the window off the button.
- By hand only (issue #6939): the Snap Layouts themselves, the look on Windows 10 and 11, two displays with different scales.
