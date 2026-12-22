"""Files the tests put into the shared site/ (used through lib.py)."""
import json
import os
from pathlib import Path


def _in_built_site(dst):
    """The file is part of a built site: its service worker manifest lists it, with the hash of the shrunk text."""
    for d in Path(dst).parents:
        m = d / "static" / "sw-manifest.json"
        if m.is_file(): return Path(dst).relative_to(d).as_posix() in json.loads(m.read_text(encoding="utf-8")).get("files", {})
    return False


def copy_file(src, dst):
    """Copy a file into the shared site/ only when it differs, by an atomic rename: tests that run together never see a half-written file.
    A file the built site already has stays: the source is the same text not shrunk, its hash is not the one of the manifest, and the offline copy of every test that runs later could not finish.
    After a change of the sources build the site again (tools/build_site.py, a few seconds)."""
    src, dst = Path(src), Path(dst)
    if dst.exists() and _in_built_site(dst): return
    b = src.read_bytes()
    if dst.exists() and dst.read_bytes() == b: return
    t = dst.with_name(f".{dst.name}.{os.getpid()}.tmp"); t.write_bytes(b); os.replace(t, dst)


def write_file(dst, text):
    """As copy_file(), for a text."""
    dst = Path(dst); b = text.encode("utf-8")
    if dst.exists() and dst.read_bytes() == b: return
    t = dst.with_name(f".{dst.name}.{os.getpid()}.tmp"); t.write_bytes(b); os.replace(t, dst)
