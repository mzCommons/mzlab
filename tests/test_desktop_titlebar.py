"""macOS desktop app: the header leaves room for the traffic lights (overlay title bar) in the page that prepare.py really builds."""
import json
import re
from pathlib import Path

import importlib.util

from css_all import app_css, app_css_names

ROOT = Path(__file__).resolve().parent.parent
CSS = (ROOT / "crates/mzlab-desktop/shim/desktop-titlebar.css").read_text(encoding="utf-8")


def _prepare(tmp_path):
    spec = importlib.util.spec_from_file_location("prep", ROOT / "crates/mzlab-desktop/prepare.py")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    site = tmp_path / "site"
    (site / "static").mkdir(parents=True)
    html = (ROOT / "mzlab/web/index.html").read_text(encoding="utf-8")
    if '<script src="static/browser.js"></script>' not in html:   # the site build packs the scripts; here only the tag prepare.py looks for is needed
        html = html.replace("</body>", '<script src="static/browser.js"></script></body>', 1)
    (site / "index.html").write_text(html, encoding="utf-8")
    for n in (*app_css_names(), "transizioni.css", "canali.css", "impostazioni-comp.css"):
        (site / "static" / n).write_text((ROOT / "mzlab/web" / n).read_text(encoding="utf-8"), encoding="utf-8")
    (site / "static" / "browser.js").write_text("", encoding="utf-8")
    (site / "static" / "sw.js").write_text("", encoding="utf-8")
    (site / "static" / "startup-pack-0123456789abcdef.json").write_text("[]", encoding="utf-8")
    dist = tmp_path / "dist"
    mod.prepare(site, dist)
    return dist


def test_titlebar_css_is_linked_after_app_css(tmp_path):
    html = (_prepare(tmp_path) / "index.html").read_text(encoding="utf-8")
    sheets = re.findall(r'<link rel="stylesheet" href="static/([^"]+)"', html)
    assert "desktop-titlebar.css" in sheets and sheets.index("desktop-titlebar.css") > sheets.index("app.css")


def test_mac_header_clears_the_traffic_lights():
    m = re.search(r"html\.desk-mac header\{[^}]*padding-left:var\(--mac-room,(\d+)px\)", CSS)
    assert m and int(m.group(1)) >= 90, "until the app says where the lights end (mac-lights.js), room for them and a free gap"
    # full screen has no lights: the room is given back only there
    assert re.search(r"html\.desk-mac\.desk-fs header\{padding-left:12px\}", CSS)


def test_no_later_rule_takes_the_room_back():
    # a stylesheet linked after the titlebar one (or an !important rule) must not reset the header's left padding
    for n in ("transizioni.css", "canali.css"):
        css = (ROOT / "mzlab/web" / n).read_text(encoding="utf-8")
        for sel, body in re.findall(r"([^{}]*\bheader\b[^{}]*)\{([^}]*)\}", css):
            assert not re.search(r"(?<![-\w])padding(-left)?\s*:", body) or "#sb-header" in sel or ".hd" in sel, (n, sel)


def test_shim_sets_the_system_class_before_any_early_return():
    js = (ROOT / "crates/mzlab-desktop/shim/desktop-shim.js").read_text(encoding="utf-8")
    cls = js.index('classList.add(mac ? "desk-mac"')
    assert cls < js.index("R.cold()")


def test_page_itself_keeps_the_room_even_if_the_app_files_are_old():
    # the web part is updated on its own: an older binary links no titlebar css and may not set the class, so the page does both
    html = (ROOT / "mzlab/web/index.html").read_text(encoding="utf-8")
    assert re.search(r'window\.__TAURI__&&/Macintosh/\.test\(navigator\.userAgent\)\)document\.documentElement\.classList\.add\("desk-mac"\)', html)
    css = app_css()
    m = re.search(r"html\.desk-mac header\{padding-left:(\d+)px;min-height:52px;box-sizing:border-box\}", css)
    assert m and int(m.group(1)) >= 90 and "min-height:52px" in css
    assert "html.desk-mac.desk-fs header{padding-left:12px}" in css


def test_lights_follow_the_header_and_not_a_fixed_number():
    """The place of the lights comes from the page (mac-lights.js -> lights_mac.rs): the behaviour is in e2e_shim_titlebar.py and, on the real window, e2e_smoke.py."""
    desk = ROOT / "crates/mzlab-desktop"
    rs, js = (desk / "src/startup.rs").read_text(encoding="utf-8"), (desk / "shim/mac-lights.js").read_text(encoding="utf-8")
    assert "traffic_light_position" not in rs and "lights_mac::start(&win)" in rs, "the window library would put them back at its own number"
    assert 'invoke("mac_lights", { y })' in js and '"--mac-room"' in js
    assert "mac-lights.js" in (desk / "prepare.py").read_text(encoding="utf-8") and "mac-lights.js" in (desk / "shim/desktop-shim.js").read_text(encoding="utf-8")
    assert "lights_cmd::mac_lights" in (desk / "src/main.rs").read_text(encoding="utf-8")


def test_desktop_dist_has_no_startup_packs(tmp_path):
    assert not list((_prepare(tmp_path) / "static").glob("startup-pack-*.json"))   # its loader never reads them


def test_empty_header_drags_and_double_click_zooms():
    js = (ROOT / "crates/mzlab-desktop/shim/header-drag.js").read_text(encoding="utf-8")
    assert "win.startDragging()" in js and "win.toggleMaximize()" in js and 'document.addEventListener("dblclick"' in js
    assert "header-drag.js" in (ROOT / "crates/mzlab-desktop/shim/desktop-shim.js").read_text(encoding="utf-8")
    assert "header-drag.js" in (ROOT / "crates/mzlab-desktop/prepare.py").read_text(encoding="utf-8")
    cap = (ROOT / "crates/mzlab-desktop/capabilities/default.json").read_text(encoding="utf-8")
    assert "core:window:allow-start-dragging" in cap and "core:window:allow-toggle-maximize" in cap


def test_every_window_call_of_the_shim_is_allowed():
    """The window of the shim tests is a fake that allows everything: the real one refuses a call with no permission, and F11 did nothing on Windows and Linux."""
    app = ROOT / "crates/mzlab-desktop"
    allowed = json.loads((app / "capabilities/default.json").read_text(encoding="utf-8"))["permissions"]
    js = "\n".join(p.read_text(encoding="utf-8") for p in sorted((app / "shim").glob("*.js")))
    calls = set(re.findall(r"\b(?:W|win|getCurrentWindow\(\))\.([a-z][A-Za-z]+)\(", js)) - {"onResized"}   # listening to events is in core:default
    assert {"setFullscreen", "close", "minimize", "startDragging"} <= calls
    missing = {c for c in calls if "core:window:allow-" + re.sub("[A-Z]", lambda m: "-" + m[0].lower(), c) not in allowed}
    assert not missing, f"no permission in capabilities/default.json: {sorted(missing)}"


def test_free_space_of_tab_strip_and_toolbar_drags():
    """The toolbar (#stbar) and the tab strip (#nav) fill most of the header: their empty space must drag the window (it did not before 21 Dec 2026), only controls keep their click.
    The behaviour is in e2e_shim_titlebar.py; here the rule's text: no container is excluded, the listener is on the document at once, and full screen is left out."""
    js = (ROOT / "crates/mzlab-desktop/shim/header-drag.js").read_text(encoding="utf-8")
    line = next(l for l in js.splitlines() if l.startswith("const CONTROLS ="))
    assert "#stbar" not in line and "nav," not in line and ".hq" not in line, line
    assert "button" in line and "input" in line and "#win-ctl" in line and "[role=menu]" in line, line
    assert 'document.addEventListener("mousedown"' in js and "document.fullscreenElement" in js


def test_windows_bar_words_are_the_same_on_both_sides():
    """caption_cmd.rs sends a word, caption.js has one action for each; the rest is in e2e_shim_titlebar.py and, on the real window, e2e_smoke.py."""
    desk = ROOT / "crates/mzlab-desktop"
    rs, js = (desk / "src/caption_cmd.rs").read_text(encoding="utf-8"), (desk / "shim/caption.js").read_text(encoding="utf-8")
    sent = set(re.findall(r'Say::\w+(?:\(\w+\))? => "(\w+)"', rs))
    assert sent == {"over", "down", "out", "click", "active", "idle"}
    assert sent == set(re.findall(r"^    (\w+): \(\) =>", js, re.M))
    assert "caption.js" in (desk / "prepare.py").read_text(encoding="utf-8")
    assert re.search(r"html\.desk-win #win-ctl button\{height:32px\}", CSS) and "#win-ctl button{width:46px" in CSS


def test_first_press_on_an_inactive_mac_window_reaches_the_header():
    rs = (ROOT / "crates/mzlab-desktop/src/startup.rs").read_text(encoding="utf-8")
    assert ".accept_first_mouse(true)" in rs.split("TitleBarStyle::Overlay", 1)[1].split("}", 1)[0]


def test_window_opens_maximised_not_fullscreen():
    # the first start (nothing kept yet); later starts open as the window was closed (window_state.rs, its own Rust tests)
    rules = (ROOT / "crates/mzlab-desktop/src/window_state.rs").read_text(encoding="utf-8")
    first = rules.split("let Some(sv) = saved else {", 1)[1].split("};", 1)[0]
    assert "maximized: true" in first and "fullscreen: false" in first
    keep = (ROOT / "crates/mzlab-desktop/src/window_keep.rs").read_text(encoding="utf-8")
    assert ".center().maximized(true)" in keep and ".fullscreen(true)" not in keep


def test_mac_3d_readout_clears_the_traffic_lights():
    """dialog.m3d covers the whole window (the only full-window dialog): its read-out starts right of the lights, full screen gives the room back."""
    m = re.search(r"html\.desk-mac dialog\.m3d \.m3d-read\{left:var\(--mac-room,(\d+)px\)\}", CSS)
    assert m and int(m.group(1)) >= 90, "the lights end at about 84 px"
    assert re.search(r"html\.desk-mac\.desk-fs dialog\.m3d \.m3d-read\{left:12px\}", CSS)
    # the page rule it overrides is the one of mappa3d.js (left:12px): the specificity of the shim rule is higher
    assert re.search(r"\.m3d-read\{position:absolute;left:12px", (ROOT / "mzlab/web/mappa3d.js").read_text(encoding="utf-8"))
    # no other dialog of the page is full window (inset:0 with 100vw): a new one must be added to the shim
    for js in (ROOT / "mzlab/web").glob("*.js"):
        t = js.read_text(encoding="utf-8")
        for sel in re.findall(r"(dialog[\w.#-]*)\{[^}]*(?:width:100vw|inset:0)", t):
            assert sel == "dialog.m3d", (js.name, sel)


def test_the_size_check_sees_the_window_procedures():
    """`extern "system" fn` starts a function of its own: before, its lines counted for the function above it."""
    import sys
    sys.path.insert(0, str(ROOT / "tools"))
    import indice
    names = [m.group(3) for line in (ROOT / "crates/mzlab-desktop/src/caption_win.rs").read_text(encoding="utf-8").splitlines() if (m := indice.RS_DEF.match(line))]
    assert {"button_proc", "parent_proc", "on_resize_edge"} <= set(names), names


def test_windows_manifest_allows_the_window_on_the_maximise_button():
    """Without the Windows 10 entry Windows refuses the layered child window of caption_win.rs; the common controls stay as in the manifest of tauri-build."""
    desk = ROOT / "crates/mzlab-desktop"
    manifest = (desk / "windows/app.manifest").read_text(encoding="utf-8")
    assert "windows/app.manifest" in (desk / "build.rs").read_text(encoding="utf-8")
    assert 'supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"' in manifest
    assert "Microsoft.Windows.Common-Controls" in manifest
