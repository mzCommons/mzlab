"""The page of the Mac app in one file, `web.pack`, kept once in the bundle (Contents/Resources). Tauri compiles the page into the program, and the program for
Apple silicon and Intel is two programs: the page was in there twice. Read by src/web_file.rs, which has the layout too:
`mzweb/1\\n`, the length of the index (8 bytes, little endian), the index [[path, start, stored, size], ...], then the files, zstd each (as they are
when zstd does not make them smaller: stored == size). Called by prepare.py on a Mac; it needs the `zstd` program, which the runners have."""
import json
import os
import shutil
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

MAGIC = b"mzweb/1\n"
NAME = "web.pack"


def packed(f: Path) -> tuple[bytes, int]:
    raw = f.read_bytes()
    z = subprocess.run(["zstd", "-q", "-c", "-19", "--single-thread", f"--stream-size={len(raw)}"], input=raw, stdout=subprocess.PIPE, check=True).stdout
    return (z if len(z) < len(raw) else raw), len(raw)


def build(dist: Path, out: Path) -> None:
    """Writes `out` with every file of `dist`."""
    if not shutil.which("zstd"):
        sys.exit("the page of the Mac app needs the zstd program (brew install zstd)")
    files = sorted(p for p in dist.rglob("*") if p.is_file())
    with ThreadPoolExecutor(os.cpu_count()) as pool:
        bodies = list(pool.map(packed, files))
    index, at = [], 0
    for f, (body, size) in zip(files, bodies, strict=True):
        index.append(["/" + f.relative_to(dist).as_posix(), at, len(body), size])
        at += len(body)
    head = json.dumps(index, separators=(",", ":")).encode()
    with out.open("wb") as o:
        o.write(MAGIC + len(head).to_bytes(8, "little") + head)
        o.writelines(body for body, _ in bodies)
    print(f"{out.name}: {len(files)} files, {sum(size for _, size in bodies)} -> {out.stat().st_size} B")
