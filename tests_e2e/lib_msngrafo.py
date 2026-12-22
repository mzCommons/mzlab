"""Builds the .wasm msngrafo into site/static/wasm-feat (manifest entry with its SHA-256) when the built site does not have it, and copies the page sources the tests change."""
import hashlib, json, shutil, subprocess, sys, tempfile
from pathlib import Path
from lib import ROOT, write_file
from lib_copie import copy_site_file
from flock_util import lock_exclusive

PAGE_FILES = ("rust-msngrafo.js", "rust-msngrafo-nativo.js", "rust-msngrafo-pagina.js", "rust-worker.js", "rust-bridge.js", "rust-bridge-info.js", "browser.js", "infusione-grafo-avanza.js", "infusione-grafo-stato.js", "infusione-grafo.js")


def prepare():
    # Share build_feat's lock through the final reseal, including the warm-cache path.
    with (Path(tempfile.gettempdir()) / "mzlab-build-feat.lock").open("a+b") as lock:
        lock_exclusive(lock)
        _prepare_locked()


def _prepare_locked():
    feat = ROOT / "site" / "static" / "wasm-feat"
    mod = feat / "msngrafo"
    if not (mod / "mzlab_msngrafo_wasm_bg.wasm").exists():
        sh = lambda *a: subprocess.run(a, cwd=ROOT, check=True, capture_output=True)
        sh("cargo", "build", "--locked", "--release", "--target", "wasm32-unknown-unknown", "-p", "mzlab-msngrafo-wasm")
        mod.mkdir(parents=True, exist_ok=True)
        sh("wasm-bindgen", "--target", "web", "--no-typescript", "--out-dir", str(mod), "target/wasm32-unknown-unknown/release/mzlab_msngrafo_wasm.wasm")
        if shutil.which("wasm-opt"):
            bg = str(mod / "mzlab_msngrafo_wasm_bg.wasm")
            sh("wasm-opt", "-Oz", "--enable-bulk-memory", "--enable-sign-ext", "--enable-mutable-globals", "--enable-nontrapping-float-to-int", "-o", bg, bg)
        mp = feat / "manifest.json"
        m = json.loads(mp.read_text()) if mp.exists() else {}
        m["msngrafo"] = {"js": "msngrafo/mzlab_msngrafo_wasm.js", "wasm": "msngrafo/mzlab_msngrafo_wasm_bg.wasm", "sha256": hashlib.sha256((mod / "mzlab_msngrafo_wasm_bg.wasm").read_bytes()).hexdigest()}
        write_file(mp, json.dumps(m, indent=1))
    for f in PAGE_FILES:
        copy_site_file(ROOT / "mzlab" / "web" / f, ROOT / "site" / "static" / f)
    # the copies (sources, not the minified build) and the new module change the site: seal it again, or the service worker never caches them
    subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--build-json"], cwd=ROOT, check=True, capture_output=True)
