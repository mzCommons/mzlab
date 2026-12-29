"""Leaf decoration: only the side-panel hint keeps it (decorative, drawn horizontal, gliding down once (and staying) just when motion is allowed); the drop area has none and no dead CSS is left."""
import re
from pathlib import Path

from css_all import app_css

WEB = Path(__file__).resolve().parent.parent / "mzlab" / "web"
CSS = app_css(WEB)
HTML = (WEB / "index.html").read_text(encoding="utf-8")


def test_leaf_svg_is_decorative():
    m = re.search(r'<svg class="leaf"[^>]*>', HTML)
    assert m and 'aria-hidden="true"' in m.group(0) and 'focusable="false"' in m.group(0)


def test_drop_area_has_no_leaf():
    drop = HTML[HTML.index('<div id="drop"'):][:900]
    assert "leaf" not in drop
    assert "leaf-drop" not in CSS


def test_animation_only_when_motion_allowed():
    outside = re.sub(r"@media \(prefers-reduced-motion:no-preference\)\{.*?\}\}\n", "", CSS, flags=re.S)
    assert "leaf-fall 9s" not in outside
    assert "prefers-reduced-motion:no-preference){:root:not([data-a11y-reduce]) .empty-leaf:not(.rest) .leaf{animation:leaf-fall 9s ease-in-out 1 forwards}" in CSS


def test_leaf_is_horizontal_and_falls_once_and_stays():
    m = re.search(r'<svg class="leaf"[^>]*viewBox="0 0 (\d+) (\d+)"', HTML)
    assert m and int(m.group(1)) > 1.4 * int(m.group(2)) and "rotate(" not in re.search(r'<svg class="leaf".*?</svg>', HTML, re.S).group(0)
    kf = re.search(r"@keyframes leaf-fall\{(.*)\}\}", CSS).group(1)
    pts = [(int(x), int(y), int(r)) for x, y, r in re.findall(r"translate\((-?\d+)(?:px)?,(-?\d+)(?:px)?\) rotate\((-?\d+)(?:deg)?\)", kf)]
    assert pts[0][1] < pts[-1][1] and pts[-1][:2] == (0, 0), "falls down to the resting place"
    assert max(abs(x) for x, _, _ in pts) <= 45, "the sway fits the 280px minimum panel"
    ys = [y for _, y, _ in pts]
    assert ys == sorted(ys), "it never climbs back"
    assert not re.search(r"(width|height|top|left|margin)\s*:", kf), "transform/opacity only: no layout shift"


def test_leaf_plays_once_and_rests_visible():
    rule = re.search(r"\.empty-leaf:not\(\.rest\) \.leaf\{animation:([^}]*)\}", CSS).group(1)
    assert "infinite" not in rule and re.search(r"\s1\s+forwards$", rule), rule
    last = re.search(r"@keyframes leaf-fall\{.*[,}](\d+%|to)\{([^}]*)\}\}", CSS)
    assert last.group(1) == "100%" and "opacity:1" in last.group(2), "ends visible at rest"
    assert "opacity:0" not in re.search(r"@keyframes leaf-fall\{.*\}\}", CSS).group(0).split("12%")[1], "never fades out after landing"
    bar = (WEB / "barra.js").read_text(encoding="utf-8")
    assert "played" in bar and "rest" in bar, "a re-render of the same line rests at once"


def test_hidden_panel_pauses_the_loop():
    assert "[hidden] .empty-leaf .leaf" in CSS and "animation-play-state:paused" in CSS


def test_one_drawing_shared_by_every_panel():
    assert len(re.findall(r'<svg class="leaf"', HTML)) == 1
    bar = (WEB / "barra.js").read_text(encoding="utf-8")
    assert "EMPTYLEAF" in bar and "svg.leaf" in bar and "baseLeaf" in bar
    for f in ("liste-panel.js", "tables.js", "calc-qui-ui.js"):
        assert "EMPTYLEAF" in (WEB / f).read_text(encoding="utf-8"), f


def test_home_leaf_wind_is_lazy_and_uses_seven_species():
    boot = (WEB / "carica.js").read_text(encoding="utf-8")
    startup = re.search(r"var L = \[(.*?)\];", boot, re.S).group(1)
    assert "leaf-wind.js" not in startup
    area = (WEB / "area-lavoro.js").read_text(encoding="utf-8")
    assert 'loadScript("m:leaf-wind.js")' in area and "LEAFWIND" in area
    lw = (WEB / "leaf-wind.js").read_text(encoding="utf-8")
    for kind in ("ginkgo", "samara", "beech", "oak", "maple", "birch", "olive"):
        assert f'id: "{kind}"' in lw, kind
    assert "FRAME.next" in lw and "FRAME.cancel" in lw and "FRAME.calm" in lw
    assert "requestAnimationFrame" not in lw and "cancelAnimationFrame" not in lw
    assert "innerHTML" not in lw


def test_home_leaf_css_only_hides_pre_mount_when_motion_allowed():
    assert "#fl-hint[data-leaf-live] .leaf{animation:none}" in CSS
    outside = re.sub(r"@media \(prefers-reduced-motion:no-preference\)\{.*?\}\}\n", "", CSS, flags=re.S)
    assert "opacity:0" not in outside or "#fl-hint" not in outside.split("opacity:0")[0].splitlines()[-1]



def test_seasonal_drawings_and_decks():
    import subprocess
    subprocess.run(["node", str(Path(__file__).with_name("leaf_seasons_node.mjs"))], check=True)


def test_input_is_push_only_no_magnet():
    # The latest owner request: nearby passes only push (any speed), nothing attaches to the pointer.
    src = (WEB / "leaf-magnet.js").read_text(encoding="utf-8") + (WEB / "leaf-wind.js").read_text(encoding="utf-8")
    for word in ("attached", "heading", "magnet\"", "step(dt)"):
        assert word not in src, word
    assert "h.stroke(" in src


def test_pile_is_light_and_motion_only_when_allowed():
    pile = (WEB / "leaf-pile.js").read_text(encoding="utf-8")
    wind = (WEB / "leaf-wind.js").read_text(encoding="utf-8")
    assert "leaf-pile.js" in wind and "FRAME.calm()" in pile, "no new drop under reduced motion"
    assert "requestAnimationFrame" not in pile and "innerHTML" not in pile
    assert re.findall(r"transition = `([a-z-]+) ", pile) == ["opacity"], "the fade is opacity only"
    assert "MAX_ITEMS" in pile and "pointer-events:none" in pile and "aria-hidden" in pile
