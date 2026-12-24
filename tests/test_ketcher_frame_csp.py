"""The editor frame (Ketcher) carries its own policy on the site, the same one the desktop window sends for it (`FRAME_CSP`, update_serve.rs): a script
injected through a drawing file cannot be inline, come from a string (`eval`, `blob:`) or another host, and cannot send data out (SEC-DRAW-FRAME-ORIGIN).
In a browser: tests_e2e/e2e_draw_frame_policy.py."""
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FRAME = ROOT / "mzlab/web/vendor/ketcher/index.html"
SERVE = ROOT / "crates/mzlab-desktop/src/update_serve.rs"


def meta_csp() -> str:
    m = re.search(r'<meta http-equiv="Content-Security-Policy" content="([^"]+)"', FRAME.read_text(encoding="utf-8"))
    assert m, "the editor frame has no Content-Security-Policy meta"
    return m.group(1)


def test_frame_policy_is_the_one_of_the_desktop_window():
    m = re.search(r'const FRAME_CSP: &str = "([^"]+)";', SERVE.read_text(encoding="utf-8"))
    assert m and m.group(1) == meta_csp()


ALLOWED = {
    "default-src": {"'self'"},
    "script-src": {"'self'", "'wasm-unsafe-eval'"},   # no eval and no blob: a string never becomes a script
    "worker-src": {"'self'", "blob:"},
    "style-src": {"'self'", "'unsafe-inline'"},
    "img-src": {"'self'", "data:", "blob:"},
    "font-src": {"'self'", "data:"},
    "connect-src": {"'self'", "data:", "blob:"},
    "object-src": {"'none'"},
    "base-uri": {"'none'"},
}


def test_frame_policy_blocks_inline_script_and_outside_hosts():
    csp = {}
    for d in meta_csp().split(";"):
        name, *tokens = d.split()
        assert name not in csp, f"{name} is given twice"
        csp[name] = set(tokens)
    assert set(csp) == set(ALLOWED), "a directive was added or dropped"
    for name, tokens in csp.items():
        assert tokens <= ALLOWED[name], f"{name}: {sorted(tokens - ALLOWED[name])} is not an allowed source"
