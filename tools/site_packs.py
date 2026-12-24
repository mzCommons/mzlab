"""Packs of the built site (static/packs/): the files the service worker keeps for offline use, in a few zstd streams for a cache that is still
empty. One stream lets the .wasm modules share their common code, which gzip on each file cannot: about half the transfer. `index.json` lists each
pack: {file, sha256, files: [[path, size], ...]}, the files joined in that order. The worker checks every file against static/sw-manifest.json
and takes one by one whatever a pack does not give (docs/agenti/service-worker.md), so a site without packs works too.
`draw.json` is the same list for the drawing editor (Ketcher, in the cache of the big files), with the SHA-256 of its files, which the manifest does not name.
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
DRAW = "static/vendor/ketcher/"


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


def draw_groups(out: Path) -> list[list[str]]:
    """The editor's files the worker can name: the text first, then Indigo (11.8 MB, one file, so a pack over MAX_RAW)."""
    names = sorted((p.suffix, p.relative_to(out).as_posix()) for p in (out / DRAW).rglob("*") if p.is_file())
    return [g for g in ([n for s, n in names if s in TEXT], [n for s, n in names if s == ".wasm"]) if g]


def pack(out: Path, paths: list[str]) -> dict:
    """Writes one pack and returns its line of the index."""
    bodies = [(out / p).read_bytes() for p in paths]
    raw = b"".join(bodies)
    packed = subprocess.run(["zstd", "-q", "-c", "-19", "--zstd=wlog=23", "--no-check", "--single-thread", f"--stream-size={len(raw)}"],
                            input=raw, stdout=subprocess.PIPE, check=True).stdout
    sha = hashlib.sha256(packed).hexdigest()
    name = f"{DIR}{sha[:16]}.zst"
    (out / name).write_bytes(packed)
    print(f"{name}: {len(paths)} files, {len(raw)} -> {len(packed)} B")
    return {"file": name, "sha256": sha, "files": [[p, len(b)] for p, b in zip(paths, bodies, strict=True)]}


def build(out: Path, files: dict[str, int]) -> bool:
    """Writes static/packs/ for `files` (path -> size); False when there is no zstd program."""
    root = out / DIR
    shutil.rmtree(root, ignore_errors=True)
    if not shutil.which("zstd"):
        print("::warning::no zstd program: the site has no packs for the offline copy")
        return False
    root.mkdir(parents=True)

    def write(name: str, doc) -> None:
        (root / name).write_text(json.dumps(doc, separators=(",", ":")), encoding="utf-8")

    write("index.json", [pack(out, g) for g in groups(files)])
    draw = draw_groups(out)
    write("draw.json", {"packs": [pack(out, g) for g in draw], "sums": {p: hashlib.sha256((out / p).read_bytes()).hexdigest() for g in draw for p in g}})
    return True
