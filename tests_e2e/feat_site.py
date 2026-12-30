"""Shared by the e2e of mzFinder in the browser (e2e_feat_worker.py, e2e_feat_run.py): the .wasm `hr` of crates/mzlab-feat-wasm built into a folder with the workers, and a server for it."""
import os, shutil, subprocess, sys, threading
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from lib import ROOT, free_port
sys.path.insert(0, str(ROOT / "tests")); sys.path.insert(0, str(ROOT / "tools"))
import moduli
from cargo_util import wasm_module

def sh(*a, cwd=ROOT):
    return subprocess.run(a, cwd=cwd, check=True, capture_output=True, encoding="utf-8").stdout

def site_cargo(*a):
    """`cargo build ...` with the flags of the site modules (tools/cargo_wasm.sh, the cdylib alone, so LTO runs)."""
    return subprocess.run(["bash", str(ROOT / "tools/cargo_wasm.sh"), *a[1:]], cwd=ROOT, check=True, capture_output=True, encoding="utf-8", env={**os.environ, "MZLAB_WASM_CDYLIB": "1"})

def build_wasm(tmp: Path):
    """hr/ in `tmp`: the module `hr` as the site ships it (features, optimiser passes and cap of tools/moduli/hr.toml), one file for `feat` and `proofs`, and the workers of TP_Mine/files.
    Copied from site/static when built there (CI, shared local site: nothing compiles twice), else built.
    Returns its size and the inclusive byte limit; tools/wasm_opt.sh fails when the file is beyond it. None without wasm-opt."""
    row = moduli.load_manifests()["hr"]
    out = tmp / "hr"
    ready = ROOT / "site" / "static" / "wasm-feat" / "hr"
    if (ready / "mzlab_feat_wasm_bg.wasm").exists():
        shutil.copytree(ready, out)
        # the size is the one the build shipped: a strict build ran wasm-opt and its gate, any other may have left the file as compiled
        size = {"bytes": (out / "mzlab_feat_wasm_bg.wasm").stat().st_size, "limit": moduli.tollerato(row["tetto"])} if os.environ.get("MZLAB_WASM_OPT_STRICT") == "1" else None
    else:
        size = _compile(out, row)
    for n in ("feat-worker.js", "feat-known.js", "feat-align.js", "feat-write.js", "feat-run.js"):
        shutil.copy(ROOT / "TP_Mine/files" / n, tmp / n)
    (tmp / "index.html").write_text("<!doctype html><meta charset=utf-8><title>feat</title><body>feat</body>")
    return size

def _compile(out: Path, row: dict):
    """The module `hr` built and optimised into `out`."""
    _, package, flags, cap, passes = moduli.riga(row).split("|")
    module = wasm_module("--target", "wasm32-unknown-unknown", "-p", package, *flags.split(), runner=site_cargo)   # its own copy: other e2e build other features
    sh("wasm-bindgen", "--target", "web", "--no-typescript", "--out-dir", str(out), str(module))
    bg = out / "mzlab_feat_wasm_bg.wasm"
    log = sh("bash", "tools/wasm_opt.sh", str(bg), cap, "hr", passes)
    return {"bytes": bg.stat().st_size, "limit": moduli.tollerato(row["tetto"])} if "(optimised)" in log else None

class Quiet(SimpleHTTPRequestHandler):
    def log_message(self, *a): pass

def serve(tmp: Path):
    port = free_port()
    srv = ThreadingHTTPServer(("127.0.0.1", port), partial(Quiet, directory=str(tmp)))
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    return srv, f"http://127.0.0.1:{port}/"
