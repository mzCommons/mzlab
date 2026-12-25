"""The light tints of the settings (Paper, Sage, Lavender, Sky; data-tone in app.css): every one defines the same variables, and text,
details and the active control stay readable (WCAG AA 4.5:1) on each of its backgrounds."""
import re

from css_all import app_css
from test_contrasto_temi import _rgb, _ratio

CSS = app_css()
TONES = ("paper", "sage", "lavender", "sky")
NAMES = ("--bg", "--panel", "--line", "--ink", "--muted", "--accent", "--sel", "--soft", "--tint")


def _tone(name):
    m = re.search(r":root\[data-tone=" + name + r"\]\[data-theme=light\]:not\(\[data-a11y-bg=hc\]\)\{([^}]*)\}", CSS)
    assert m, name
    return dict(re.findall(r"(--[a-z-]+):(#[0-9a-f]{6})", m.group(1)))


def test_every_tone_defines_the_same_variables():
    for t in TONES:
        assert tuple(sorted(_tone(t))) == tuple(sorted(NAMES)), t


def test_system_light_gets_the_same_values():
    for t in TONES:
        m = re.search(r"@media \(prefers-color-scheme:light\)\{:root\[data-tone=" + t + r"\]:not\(\[data-theme\]\):not\(\[data-a11y-bg=hc\]\)\{([^}]*)\}\}", CSS)
        assert m and dict(re.findall(r"(--[a-z-]+):(#[0-9a-f]{6})", m.group(1))) == _tone(t), t


def test_text_and_details_readable():
    for t in TONES:
        v = _tone(t)
        for bg in ("--bg", "--panel", "--sel", "--soft", "--tint"):
            for fg in ("--ink", "--muted", "--accent"):
                r = _ratio(_rgb(v[fg]), _rgb(v[bg]))
                assert r >= 4.5, f"{t}: {fg} on {bg} = {r:.2f}"
