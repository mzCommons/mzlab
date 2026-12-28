"""The bytes of an item of the reference library (`library.py`), with no request to GitHub: which files a run has, their hashes, the id
that comes from them, the tar of several files and the parts under the asset limit."""
import hashlib
import os
import sys
import tarfile
from pathlib import Path

PART = 1_900_000_000          # under GitHub's 2 GiB per asset, with room for the request
CHUNK = 8 << 20


class Fail(Exception):
    def __init__(self, msg: str, code: int = 1):
        super().__init__(msg)
        self.code = code


def log(msg: str) -> None:
    print(msg, file=sys.stderr, flush=True)


def sha256_of(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        while b := f.read(CHUNK):
            h.update(b)
    return h.hexdigest()


def members(paths: list[Path]) -> list[tuple[Path, str]]:
    """Every file of the run with its name inside the item: a folder (.d) keeps its relative tree, a file its own name."""
    out = []
    for p in paths:
        if p.is_dir():
            out += [(f, f.relative_to(p.parent).as_posix()) for f in sorted(p.rglob("*")) if f.is_file()]
        else:
            out.append((p, p.name))
    names = [n for _, n in out]
    if len(set(names)) != len(names):
        raise Fail("two files of the item have the same name", 2)
    return out


def describe(files: list[tuple[Path, str]]) -> list[dict]:
    rows = []
    for p, name in files:
        log(f"hashing {name}")
        rows.append({"path": name, "size": p.stat().st_size, "sha256": sha256_of(p)})
    return rows


def item_id(rows: list[dict]) -> str:
    """The id comes from the bytes: the first 16 hex of the SHA-256 of one file, or of the sorted (path, sha256) list of several."""
    if len(rows) == 1:
        return rows[0]["sha256"][:16]
    text = "\n".join(f"{r['path']}\t{r['sha256']}" for r in sorted(rows, key=lambda r: r["path"]))
    return hashlib.sha256(text.encode()).hexdigest()[:16]


def digest(a: dict) -> str:  # "" when GitHub gives none
    return (a.get("digest") or "").removeprefix("sha256:")


def blob(files: list[tuple[Path, str]], tmp: Path) -> Path:
    """The bytes to upload: the file itself, or a plain tar (no compression, members unchanged, no dates: a second copy of the run makes the same tar) of several."""
    if len(files) == 1:
        return files[0][0]
    out = tmp / "item.tar"
    with tarfile.open(out, "w", format=tarfile.PAX_FORMAT) as t:
        for p, name in files:
            t.add(p, arcname=name, recursive=False, filter=lambda m: m.replace(mtime=0, uid=0, gid=0, uname="", gname="", mode=0o644, deep=False))
    return out


def cut(src: Path, iid: str, tmp: Path, part: int = PART) -> list[Path]:
    """`<id>.00`, `<id>.01`, ... : byte ranges of `src`; one part is a link to the source, no copy."""
    size = src.stat().st_size
    if size <= part:
        dst = tmp / f"{iid}.00"
        os.symlink(src.resolve(), dst)
        return [dst]
    parts = []
    with open(src, "rb") as f:
        for i in range((size + part - 1) // part):
            dst = tmp / f"{iid}.{i:02d}"
            left = part
            with open(dst, "wb") as o:
                while left and (b := f.read(min(CHUNK, left))):
                    o.write(b)
                    left -= len(b)
            parts.append(dst)
    return parts


def join(parts: list[Path], dst: Path) -> None:
    with open(dst, "wb") as o:
        for p in parts:
            with open(p, "rb") as f:
                while b := f.read(CHUNK):
                    o.write(b)
