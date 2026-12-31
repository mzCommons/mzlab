"""Packs of the built site (static/packs/): the files the service worker keeps for offline use, in a few zstd streams for a cache that is still
empty. One stream lets the .wasm modules share their common code, which gzip on each file cannot: about half the transfer. `index.json` lists each
pack: {file, sha256, files: [[path, size], ...]}, the files joined in that order. The worker checks every file against static/sw-manifest.json
and takes one by one whatever a pack does not give (docs/agenti/service-worker.md), so a site without packs works too.
A pack of modules starts from modules that are in the cache already (`prefix`: the engine, then the packs before it): the worker puts them in front of
the stream as stored blocks, so what they share with the pack is not sent again.
`delta.json` is for a browser that has an earlier version: {path: {size, from: {SHA-256 of the earlier copy: [file, sha256]}}}, each file a pack of one
module whose prefix is that earlier copy. A copy the list does not name takes the packs or the whole file.
`draw.json` is the same list for the drawing editor (Ketcher, in the cache of the big files), with the SHA-256 of its files, which the manifest does not name.
Called by tools/build_site.py --build-json --packs (pages.yml). It needs the `zstd` program; without it there are no packs.
"""
from __future__ import annotations

import hashlib
import json
import os
import posixpath
import re
import shutil
import subprocess
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import startup_packs

DIR = "static/packs/"
MAX_RAW = 4 << 20      # unpacked size of a pack: the decoder holds the worker while it runs
MAX_ALL = 12 << 20     # the same with its prefix: the memory of the decoder, about what the pack of Indigo takes
WINDOW = 24            # log2 of the window of a pack with a prefix: over MAX_ALL, so the whole prefix is within reach
TEXT = (".js", ".json", ".css", ".html", ".svg")      # the types sw.js can name (MIME); the others are already compressed
ENGINE = "static/wasm/mzlab_wasm_bg.wasm"             # every page load asks for it before the fill starts
STARTUP = "static/startup-pack-"                      # idem
WARM = ("static/wasm-feat/flowplan/",)     # idem: the plan compiler of Flow (flowplan-wasm.js), so it is in no pack
DRAW = "static/vendor/ketcher/"
ON_USE = DRAW + "assets/index.modern-"                 # the rare parts of the editor, loaded on their first use (tools/ketcher_on_demand.py): nothing takes them ahead
WORTH = 6              # a difference is kept when it is at most 1/6 of the module: in a pack a module travels in about 1/4 of its size

# What the page asks for, one after the other, when a file opens: a first visit takes them ahead in one small pack (`first_visit` in build_site.py),
# and they are the first pack of the offline copy, with OPENING_MODULES: a network lost early in a visit does not stop a file from opening
OPENING = ("amplifica", "cartella-puntata", "closable", "columns-samples", "dad-mrm", "dda-marcatori", "dda-naviga", "decima", "empty-hint", "file-tones", "formati-noti", "groups-tab", "infusione", "infusione-albero", "infusione-menu", "lettori-worker",
           "libreria-corpo", "ms2-annotations", "new-file-watch", "panel-menu", "peaks-kernel", "peaks-worker", "rust-scalda", "spectrum-list", "spettro-ident", "tic-fondo-ui", "tic-provvisorio", "tooltip", "touch",
           "wiff-choose", "wiff-pair", "xic-lente", "xic-provvisorio",
           "columns-order", "dda-elenco", "groups", "libreria-cartella", "libreria-package", "libreria-pulizia", "libreria-rete", "libreria-scarica", "libreria-worker", "tour-dopo")
# The .wasm modules an opened file takes by itself (the engine routes of the spectrum panel, the library reader), each with its glue
OPENING_MODULES = ("wasm-feat/rotte/mzlab_rotte_wasm", "wasm-lib/mzlab_lib_wasm")


def start_files(out: Path) -> set[str]:
    """The scripts the page takes by itself while it starts: those of index.html and of the loader's list, the two workers, and what they import."""
    static, seen = out / "static", set()
    if not (static / "carica.js").is_file():
        return seen
    names = startup_packs.loader_list((static / "carica.js").read_text(encoding="utf-8"))
    todo = ["static/" + n.removeprefix("m:") for n in (*names, *startup_packs.HEAD, "shell.js", "browser.js", "lr.js", "rust-bridge.js", "rust-worker.js", "idx-worker.js", "lang/en-resto.js")]
    todo += re.findall(r'(?:src|href)="(static/[^"?]+\.(?:js|css|svg))', (out / "index.html").read_text(encoding="utf-8"))
    while todo:
        p = todo.pop()
        if p in seen or not (out / p).is_file():
            continue
        seen.add(p)
        if p.endswith(".js"):
            imports = re.findall(r"""\b(?:from|import)\s*["'](\.{1,2}/[^"']+\.js)["']""", (out / p).read_text(encoding="utf-8"))
            todo += [posixpath.normpath(posixpath.join(posixpath.dirname(p), m)) for m in imports]
    return seen


def moment(path: str, start: set[str]) -> int:
    """When the page takes a text file by itself: at the start (0), with the drawing page (1), with the Flow package (2), or only on use (3).
    The worker leaves out a pack it has half of, so files of one moment travel together."""
    if path in start:
        return 0
    return 1 if path.startswith(("static/disegno-", "static/draw")) else 2 if path.startswith("static/mzfinder/") else 3


def cut(paths: list[str], files: dict[str, int]) -> list[list[str]]:
    """`paths` in runs of at most MAX_RAW, order kept."""
    out, size = [], 0
    for p in paths:
        if not out or size + files[p] > MAX_RAW:
            out.append([])
            size = 0
        out[-1].append(p)
        size += files[p]
    return out


def groups(files: dict[str, int], start: set[str] = frozenset()) -> list[tuple[list[str], list[str]]]:
    """(paths, prefix) of each pack: what opening a file takes, the other modules, then the text by moment and type (similar files stay near each other).
    The worker takes the packs in this order."""
    first = sorted(p for p in files if p == ENGINE or p.startswith(WARM) and p.endswith(".wasm"))
    wanted = {f"static/{n}.js" for n in OPENING} | {f"static/{m}{s}" for m in OPENING_MODULES for s in (".js", "_bg.wasm")}
    ahead = sorted((p for p in files if p in wanted and p not in start), key=lambda p: (p.rsplit(".", 1)[1], p))
    text = [p for p in files if p.endswith(TEXT) and not p.startswith(STARTUP) and p not in ahead]
    out, before = [], []
    for g in [*cut(ahead, files), *cut(sorted(p for p in files if p.endswith(".wasm") and p not in first and p not in ahead), files)]:
        prefix, size = [], sum(files[p] for p in g)
        for p in (*first, *sorted(before, key=lambda p: (-files[p], p))):
            if size + files[p] <= MAX_ALL:
                prefix.append(p)
                size += files[p]
        out.append((g, prefix))
        before += [p for p in g if p.endswith(".wasm")]
    for m in range(4):
        out += [(g, []) for g in cut(sorted((p for p in text if moment(p, start) == m), key=lambda p: (p.rsplit(".", 1)[1], p)), files)]
    return out


def draw_groups(out: Path) -> list[list[str]]:
    """The editor's files the worker can name: the text first, then Indigo (11.8 MB, one file, so a pack over MAX_RAW)."""
    names = sorted((p.suffix, p.relative_to(out).as_posix()) for p in (out / DRAW).rglob("*") if p.is_file() and not p.relative_to(out).as_posix().startswith(ON_USE))
    return [g for g in ([n for s, n in names if s in TEXT], [n for s, n in names if s == ".wasm"]) if g]


def zstd(raw: bytes, prefix: bytes = b"") -> bytes:
    """`raw` in one zstd frame. With a prefix, the blocks that follow it in the frame of both: the frame header of WINDOW (6 bytes), then
    only the blocks of `raw`; a decoder reads them after the prefix in stored blocks."""
    args = ["zstd", "-q", "-c", "-19", f"--zstd=wlog={WINDOW if prefix else 23}", "--no-check", "--single-thread", f"--stream-size={len(raw)}"]
    if not prefix:
        return subprocess.run(args, input=raw, stdout=subprocess.PIPE, check=True).stdout
    with tempfile.TemporaryDirectory() as d:      # a closed file: Windows lets no other program read an open temporary one
        f = Path(d) / "prefix"
        f.write_bytes(prefix)
        z = subprocess.run([*args, "--ultra", f"--patch-from={f}"], input=raw, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, check=True).stdout      # stderr: its tuning notes
    flags = z[4]
    single, has_id, size = flags >> 5 & 1, flags & 3, flags >> 6
    head = 5 + (not single) + (0, 1, 2, 4)[has_id] + ((1 if single else 0), 2, 4, 8)[size]
    return z[:4] + bytes([0, (WINDOW - 10) << 3]) + z[head:]


def pack(out: Path, paths: list[str], prefix: list[str] | None = None) -> dict:
    """Writes one pack and returns its line of the index."""
    bodies = [(out / p).read_bytes() for p in paths]
    raw, first = b"".join(bodies), [(out / p).read_bytes() for p in prefix or []]
    packed = zstd(raw, b"".join(first))
    sha = hashlib.sha256(packed).hexdigest()
    name = f"{DIR}{sha[:16]}.zst"
    (out / name).write_bytes(packed)
    print(f"{name}: {len(paths)} files, {len(raw)} -> {len(packed)} B" + (f", after {sum(map(len, first))} B of {len(first)} files" if first else ""))
    line = {"file": name, "sha256": sha, "files": [[p, len(b)] for p, b in zip(paths, bodies, strict=True)]}
    return {**line, "prefix": [[p, len(b)] for p, b in zip(prefix, first, strict=True)]} if prefix else line


def deltas(out: Path, files: dict[str, int], old: Path) -> dict:
    """The differences of the modules from their earlier copies: `old` holds one folder of .wasm files for each earlier version, laid out as static/ (tools/ci_old_modules.py)."""
    now = {p: (out / p).read_bytes() for p in files if p.endswith(".wasm")}
    todo = {}
    for f in sorted(old.glob("*/**/*.wasm")):
        path, body = "static/" + f.relative_to(old).as_posix().split("/", 1)[1], f.read_bytes()
        if path in now and body != now[path] and len(body) + len(now[path]) <= MAX_ALL:
            todo[path, hashlib.sha256(body).hexdigest()] = body

    def one(item: tuple[tuple[str, str], bytes]) -> tuple[str, str, bytes]:
        (path, sha), body = item
        return path, sha, zstd(now[path], body)

    doc, total = {}, 0
    with ThreadPoolExecutor(os.cpu_count()) as pool:
        for path, sha, z in pool.map(one, sorted(todo.items())):
            if len(z) * WORTH > len(now[path]):
                continue
            digest, total = hashlib.sha256(z).hexdigest(), total + len(z)
            name = f"{DIR}{digest[:16]}.zst"
            (out / name).write_bytes(z)
            doc.setdefault(path, {"size": len(now[path]), "from": {}})["from"][sha] = [name, digest]
    print(f"{DIR}delta.json: {sum(len(d['from']) for d in doc.values())} differences of {len(doc)} modules, {total} B, from {len(todo)} earlier copies")
    return doc


def build(out: Path, files: dict[str, int], old: Path | None = None) -> bool:
    """Writes static/packs/ for `files` (path -> size), with the differences from the modules in `old`; False when there is no zstd program."""
    root = out / DIR
    shutil.rmtree(root, ignore_errors=True)
    if not shutil.which("zstd"):
        print("::warning::no zstd program: the site has no packs for the offline copy")
        return False
    root.mkdir(parents=True)

    def write(name: str, doc) -> None:
        (root / name).write_text(json.dumps(doc, separators=(",", ":")), encoding="utf-8")

    with ThreadPoolExecutor(os.cpu_count()) as pool:      # each pack is a zstd process of its own
        write("index.json", list(pool.map(lambda g: pack(out, *g), groups(files, start_files(out)))))
    if old and old.is_dir():
        write("delta.json", deltas(out, files, old))
    draw = draw_groups(out)
    write("draw.json", {"packs": [pack(out, g) for g in draw], "sums": {p: hashlib.sha256((out / p).read_bytes()).hexdigest() for g in draw for p in g}})
    return True
