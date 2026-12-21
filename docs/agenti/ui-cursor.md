# Mouse cursor and disabled look: one small set, the same in site and app

The cursor tells a mouse or pen user what a press will do before they press. mzLab uses few shapes, each with one meaning, and the site and the desktop app show the same shape on the same element (UI-CURSOR-RULES).

## How the cursor works
- The page sets it with the CSS `cursor` property; the browser or webview draws the system's own image for that name. A canvas sets `el.style.cursor` from code on `pointermove`.
- The desktop app is the same page in the system webview: WKWebView (macOS), WebView2 (Windows), WebKitGTK (Linux). All three draw the standard CSS names with the system cursor theme, so the app needs no rule of its own.
- Touch has no cursor. A cursor is never the only sign: every action also has a label, a tooltip, a focus ring or a state.

## What the systems do
- macOS (Apple HIG, Pointing devices): arrow by default, I-beam on text, open/closed hand to move content, cross for precise selection, zoom-in to magnify, resize arrows on edges. The pointing hand means a link. "Operation not allowed" is only for a drag that cannot drop here.
- Windows (Win32 UX guide, Mouse and pointers): the hand means a link; command buttons keep the arrow; the busy pointer only when the program cannot take input; "working in background" only when nothing else shows the wait.
- Web: browsers show the arrow on `<button>`, but most web apps show the hand on every clickable control. mzLab follows the web habit in both site and app (owner choice), because many controls are icons or chips with weak affordance.

## The set
| Cursor | Meaning | Where |
|---|---|---|
| `default` | nothing happens on click, or the control is off | page, plain text, every disabled control (`:disabled`, `aria-disabled=true`) and everything inside it, a label with class `dis` |
| `pointer` | a click does something | `button`, `summary`, `select`, `a[href]`, check/radio, `label`, roles button, tab, menuitem*, option, switch, link |
| `text` | you can type here | text fields (browser default), names you rename in place |
| `grab` / `grabbing` | you can drag this to move it / you are dragging | panel headers, side panel header, group grips, plot pan (Shift), baseline points, map box |
| `crosshair` | the plot reads the value under the pointer | chromatogram, spectrum and map canvas; Draw cut tools |
| `cell` | a tool that changes data is on: a click or drag on the plot edits | integration modes, map marks (never for reading or zoom) |
| `zoom-in` | the zoom tool is on | chromatogram zoom mode |
| `ew-resize` `ns-resize` `col-resize` `row-resize` `nwse-resize` `nesw-resize` | drag to change a size or limit | plot axes, panel and side panel edges, map box edges, integration limits |
| `progress` | this area works, the page still answers | an area that loads with no other busy sign (the MSn tree, `#inf-tree[aria-busy=true]`) |

- A row that a click opens and that you can also drag (file rows) shows `pointer`: the click is the main action, the drag is found by doing it.

## Disabled look
- One dim for every disabled control: `opacity:var(--off)` (`--off` in `app-base.css`). `button:disabled` gets it by default; a component rule changes it only to keep its colours readable (the toolbar uses `--muted` text instead).
- A label around a disabled check box or radio gets the class `dis` from its code (no `:has()`: it restyles whole panels on each write, `e2e_hover_restyle`). A disabled control shows no hover change (`button:hover:where(:not(:disabled))`).
- The tooltip of a disabled control says why (`docs/agenti/actions.md`).

## Touch, pen and iPad
- Touch shows no cursor. With a trackpad or pen hover, iPadOS draws its own round pointer and may not show the CSS shapes (`cell`, `grab`, `crosshair`). So a tool that changes data always also shows a pressed tool button, a handle and a live preview of the range or point; never the cursor alone.

## Never
- `not-allowed` on a disabled control: it is the "cannot drop" sign on macOS. A disabled control shows `default`, looks grey, and its tooltip says why (`docs/agenti/actions.md`, grey buttons).
- `wait` (blocks nothing in a web page), `help` (the tooltip already helps), `move` (use `grab`), `copy`/`alias`/`no-drop` (no drag and drop of data inside the page), `none`, custom cursor images.
- A rule only for the app (`html.desk-*`) or only for the site. The only app exception is the native-style window buttons `#win-ctl` (arrow, as the system).

## Where it lives
- Global rules: `mzlab/web/app-base.css` (pointer set, disabled = default). Component rules only when the shape differs from the global one.
- Canvas shapes: `eventi.js` (hover), `pannelli.js` (`p._mode`), `mappa.js`, `mappa-estrai.js`, `integra-valli.js`.
- Check: `tests/test_cursor_rules.py` reads every web CSS and JS file (and the desktop shim) and fails on a value outside the set, a desktop-only cursor rule or a disabled rule with its own opacity. `tests_e2e/e2e_cursor_rules.py` reads the computed cursor of buttons, menu items, check box and radio labels (on and off), a field and a plot, and the disabled dim.
- CLI and MCP have no pointer: nothing to mirror. The actions behind each cursor exist in the CLI as before.
