"""Packs of the built site (static/packs/): the files the service worker keeps for offline use, in a few zstd streams for a cache that is still
empty. One stream lets the .wasm modules share their common code, which gzip on each file cannot: about half the transfer. `index.json` lists each
pack: {file, sha256, files: [[path, size], ...]}, the files joined in that order. The worker checks every file against static/sw-manifest.json
and takes one by one whatever a pack does not give (docs/agenti/service-worker.md), so a site without packs works too.
Called by tools/build_site.py --build-json --packs (pages.yml). It needs the `zstd` program; without it there are no packs.
"""
from __future__ import annotations

import hashlib
import json
import shutil
import subprocess
from pathlib import Path

DIR = "static/packs/"
MAX_RAW = 6 << 20      # unpacked size of a pack: the decoder holds the worker while it runs; half the size costs 5 % more transfer
TEXT = (".js", ".json", ".css", ".html", ".svg")      # the types sw.js can name (MIME); the others are already compressed
ENGINE = "static/wasm/mzlab_wasm_bg.wasm"             # every page load asks for it before the fill starts
STARTUP = "static/startup-pack-"                      # idem


def groups(files: dict[str, int]) -> list[list[str]]:
    """The paths of each pack: the modules, then the text by type (similar files stay near each other), cut at MAX_RAW."""
    wasm = sorted(p for p in files if p.endswith(".wasm") and p != ENGINE)
    text = sorted((p for p in files if p.endswith(TEXT) and not p.startswith(STARTUP)), key=lambda p: (p.rsplit(".", 1)[1], p))
    out = []
    for kind in (wasm, text):
        cur, size = [], 0
        for p in kind:
            if cur and size + files[p] > MAX_RAW:
                out.append(cur)
                cur, size = [], 0
            cur.append(p)
            size += files[p]
        if cur:
            out.append(cur)
    return out


def build(out: Path, files: dict[str, int]) -> bool:
    """Writes static/packs/ for `files` (path -> size); False when there is no zstd program."""
    root = out / DIR
    shutil.rmtree(root, ignore_errors=True)
    if not shutil.which("zstd"):
        print("::warning::no zstd program: the site has no packs for the offline copy")
        return False
    root.mkdir(parents=True)

    index = []
    for paths in groups(files):
        raw = b"".join((out / p).read_bytes() for p in paths)
        packed = subprocess.run(["zstd", "-q", "-c", "-19", "--zstd=wlog=23", "--no-check", "--single-thread", f"--stream-size={len(raw)}"],
                                input=raw, stdout=subprocess.PIPE, check=True).stdout
        sha = hashlib.sha256(packed).hexdigest()
        name = f"{DIR}{sha[:16]}.zst"
        (out / name).write_bytes(packed)
        index.append({"file": name, "sha256": sha, "files": [[p, files[p]] for p in paths]})
        print(f"{name}: {len(paths)} files, {len(raw)} -> {len(packed)} B")
    (root / "index.json").write_text(json.dumps(index, separators=(",", ":")), encoding="utf-8")
    return True
