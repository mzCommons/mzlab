#!/usr/bin/env python3
"""Prepares the web folder of the desktop app: `python3 tools/build_site.py` first, then `python3 crates/mzlab-desktop/prepare.py`.
Copies site/ (the page as published) to crates/mzlab-desktop/dist/ and changes only a few things there: the CSP of index.html allows the
mzlab:// protocol, static/rust-worker.js is the native one and static/desktop-shim.js is loaded before browser.js, desktop-titlebar.css after app.css; the start-up packs are left out.
With --require-modules (the packages of a release) every module of `tools/moduli.py --list-app` must be in the folder: the page of the app calls those itself, and the
app must work on a computer with no internet. The folder is also packed in web.pack, the page the app reads (web_file.py), unless --folder-only: the checks in Chromium
read the folder. Nothing of mzlab/web or tools/ is touched. Stdlib only."""
import argparse
import json
import re
import shutil
import sys
import tomllib
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import web_file  # noqa: E402

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
SITE = ROOT / "site"
DIST = HERE / "dist"

CSP_EXTRA = " mzlab: http://mzlab.localhost ipc: http://ipc.localhost"


def app_modules() -> dict[str, dict]:
    """The .wasm modules the package must carry: name -> its tools/moduli/ record (the field `app` names them)."""
    mod = {}
    for f in sorted((ROOT / "tools" / "moduli").glob("*.toml")):
        r = tomllib.loads(f.read_text(encoding="utf-8"))
        if r.get("app"):
            mod[f.stem] = r
    return mod


def missing_modules(site: Path) -> list[str]:
    """Those of them the built site has not got: no folder of files, or no entry of theirs in the manifest the page reads."""
    feat = site / "static" / "wasm-feat"
    try:
        man = json.loads((feat / "manifest.json").read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return list(app_modules())
    lost = []
    for n, r in app_modules().items():
        wasm = feat / r["uscita"].rsplit("/", 1)[1] / f"{r['pacchetto'].replace('-', '_')}_bg.wasm"
        if not wasm.is_file() or any(k not in man for k in r.get("chiavi", {})):
            lost.append(n)
    return lost


def prepare(site: Path = SITE, dist: Path = DIST, require_modules: bool = False) -> None:
    if not (site / "index.html").is_file():
        sys.exit(f"{site}/index.html not found: run python3 tools/build_site.py first")
    if require_modules and (lost := missing_modules(site)):
        sys.exit(f"the page of the app loads these .wasm modules and the folder has none of them: {', '.join(lost)}\n"
                 "build them as pages.yml does, then run tools/moduli.py --manifest site/static/wasm-feat --only NAMES")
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
    shutil.copy(HERE / "shim" / "own-files.js", static / "own-files.js")
    shutil.copy(HERE / "shim" / "header-drag.js", static / "header-drag.js")
    shutil.copy(HERE / "shim" / "caption.js", static / "caption.js")
    shutil.copy(HERE / "shim" / "mac-lights.js", static / "mac-lights.js")
    shutil.copy(HERE / "shim" / "session-last.js", static / "session-last.js")
    shutil.copy(HERE / "shim" / "desktop-titlebar.css", static / "desktop-titlebar.css")
    for pack in static.glob("startup-pack-*.json"):   # the app's loader never reads them (no `__TAURI__` pack path) and its update manifest leaves them out
        pack.unlink()
    (dist / "sw.js").unlink(missing_ok=True)   # the app is on disk: no service worker (build_site.py writes it at the root, which is the path browser.js registers)
    print(f"desktop dist ready: {dist}")


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--require-modules", action="store_true", help="stop when a module of `tools/moduli.py --list-app` is not in the built site")
    ap.add_argument("--folder-only", action="store_true", help="do not write web.pack (half a minute): the app cannot be built from this folder")
    args = ap.parse_args()
    prepare(require_modules=args.require_modules)
    if not args.folder_only:
        web_file.build(DIST, HERE / web_file.NAME)
