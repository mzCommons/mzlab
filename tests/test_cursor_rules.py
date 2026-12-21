"""Mouse cursor and disabled-look rules (UI-CURSOR-RULES, docs/agenti/ui-cursor.md).

Every cursor the site and the desktop app set comes from one small set with one meaning each,
disabled controls show the arrow and one dim (--off), and the app adds no cursor rule of its own (site = app).
"""
import re
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ALLOWED = {"default", "pointer", "text", "grab", "grabbing", "crosshair", "cell", "zoom-in", "ew-resize", "ns-resize",
           "col-resize", "row-resize", "nwse-resize", "nesw-resize", "progress", "inherit", "auto"}
CSS_VALUE = re.compile(r"cursor\s*:\s*([a-z-]+)\s*(?=[;}!\"'`]|$)", re.M)
# a file another task holds: its old value goes when that task lands (issue #6063); never add to this list
PENDING = {("mzlab/web/ident-pannello.js", "not-allowed"), ("mzlab/web/ident-pannello.js", ".45")}
RULE = re.compile(r"([^{}]*)\{([^{}]*)\}")
OFF_SEL = re.compile(r":disabled|aria-disabled=true\]|\.dis\b")
OPACITY = re.compile(r"opacity:\s*([0-9.]+)")
JS_SET = re.compile(r"\.cursor\s*=\s*([^;\n]*)")
JS_LITERAL = re.compile(r"[\"']([a-z-]*)[\"']")
COMPARED = re.compile(r"[!=]==?\s*[\"'][^\"']*[\"']")   # p.imode === "zoom" is a test, not a cursor


def files():
    out = subprocess.run(["git", "ls-files", "mzlab/web", "crates/mzlab-desktop/shim"], cwd=ROOT, capture_output=True, text=True, check=True).stdout.split()
    return [ROOT / f for f in out if f.endswith((".css", ".js", ".html")) and not re.search(r"web/(vendor|esempi)/|elements\.js$", f)]


def used():
    found = []
    for f in files():
        text = f.read_text(encoding="utf-8")
        for m in CSS_VALUE.finditer(text):
            if m.group(1) not in ("true", "false"):   # a JS object key named cursor
                found.append((f.relative_to(ROOT).as_posix(), m.group(1)))
        if f.suffix == ".js":
            for m in JS_SET.finditer(text):
                found += [(f.relative_to(ROOT).as_posix(), v) for v in JS_LITERAL.findall(COMPARED.sub("", m.group(1))) if v]
    return found


def test_cursor_values_come_from_the_set():
    bad = sorted({(f, v) for f, v in used() if v not in ALLOWED} - PENDING)
    assert not bad, f"cursor values outside docs/agenti/ui-cursor.md: {bad}"


def test_scan_finds_the_known_cursors():
    vals = {v for _, v in used()}
    assert {"pointer", "default", "crosshair", "grab", "zoom-in", "cell", "ew-resize"} <= vals, vals


def test_disabled_controls_show_the_arrow_everywhere():
    base = (ROOT / "mzlab/web/app-base.css").read_text(encoding="utf-8")
    assert ":is(button,select,input,textarea):disabled,[aria-disabled=true],[aria-disabled=true] *,label:has(input:disabled),label:has(input:disabled) span{cursor:default!important}" in base
    assert "button:disabled{opacity:var(--off)}" in base and ":root{--off:.45;" in base
    assert re.search(r"(^|[},])button,summary,select,a\[href\][^{]*\[role=tab\][^{]*\{cursor:pointer\}", base)


def test_disabled_controls_share_one_dim():
    bad = set()
    for f in files():
        for sel, body in RULE.findall(f.read_text(encoding="utf-8")):
            if OFF_SEL.search(sel):
                bad |= {(f.relative_to(ROOT).as_posix(), v) for v in OPACITY.findall(body) if v != "1"}
    bad = sorted(bad - PENDING)
    assert not bad, f"a disabled look dims with its own number, use opacity:var(--off): {bad}"


def test_the_app_adds_no_cursor_rule_of_its_own():
    shim = (ROOT / "crates/mzlab-desktop/shim/desktop-titlebar.css").read_text(encoding="utf-8")
    shim = re.sub(r"/\*.*?\*/", "", shim, flags=re.S)
    rules = [r for r in re.findall(r"[^{}]+\{[^{}]*\}", shim) if re.search(r"[{;]\s*cursor\s*:", r)]
    assert all(r.strip().startswith("#win-ctl") for r in rules), rules
