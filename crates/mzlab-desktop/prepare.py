#!/usr/bin/env python3
"""Prepares the web folder of the desktop app: `python3 tools/build_site.py` first, then `python3 crates/mzlab-desktop/prepare.py`.
Copies site/ (the page as published) to crates/mzlab-desktop/dist/ and changes only a few things there: the CSP of index.html allows the
mzlab:// protocol, static/rust-worker.js is the native one and static/desktop-shim.js is loaded before browser.js, desktop-titlebar.css after app.css; the start-up packs are left out.
Nothing of mzlab/web or tools/ is touched. Stdlib only."""
import re
import shutil
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
SITE = ROOT / "site"
DIST = HERE / "dist"

CSP_EXTRA = " mzlab: http://mzlab.localhost ipc: http://ipc.localhost"


def prepare(site: Path = SITE, dist: Path = DIST) -> None:
    if not (site / "index.html").is_file():
        sys.exit(f"{site}/index.html not found: run python3 tools/build_site.py first")
    if dist.exists():
        shutil.rmtree(dist)
    shutil.copytree(site, dist)
    index = dist / "index.html"
    html = index.read_text(encoding="utf-8")
    html, n = re.subn(r"(connect-src 'self')", r"\1" + CSP_EXTRA, html, count=1)
    if n != 1:
        sys.exit("connect-src not found in the CSP of index.html")
    tag = '<script src="static/browser.js"></script>'
    if tag not in html:
        sys.exit("browser.js script tag not found in index.html")
    html = html.replace(tag, '<script src="static/desktop-shim.js"></script>\n<script src="static/desktop-menu.js"></script>\n' + tag, 1)
    html = html.replace('<link rel="stylesheet" href="static/app.css">', '<link rel="stylesheet" href="static/app.css"><link rel="stylesheet" href="static/desktop-titlebar.css">', 1)
    index.write_text(html, encoding="utf-8")
    static = dist / "static"
    shutil.copy(HERE / "shim" / "desktop-worker.js", static / "rust-worker.js")
    shutil.copy(HERE / "shim" / "desktop-shim.js", static / "desktop-shim.js")
    shutil.copy(HERE / "shim" / "desktop-menu.js", static / "desktop-menu.js")
    shutil.copy(HERE / "shim" / "export-saved.js", static / "export-saved.js")
    shutil.copy(HERE / "shim" / "drop-hint.js", static / "drop-hint.js")
    shutil.copy(HERE / "shim" / "header-drag.js", static / "header-drag.js")
    shutil.copy(HERE / "shim" / "caption.js", static / "caption.js")
    shutil.copy(HERE / "shim" / "session-last.js", static / "session-last.js")
    shutil.copy(HERE / "shim" / "desktop-titlebar.css", static / "desktop-titlebar.css")
    for pack in static.glob("startup-pack-*.json"):   # the app's loader never reads them (no `__TAURI__` pack path) and its update manifest leaves them out
        pack.unlink()
    (static / "sw.js").unlink(missing_ok=True)   # the app is on disk: no service worker (it cannot register on a custom scheme)
    print(f"desktop dist ready: {dist}")


if __name__ == "__main__":
    prepare()
