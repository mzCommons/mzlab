#!/usr/bin/env python3
"""Packs the files of a .deb again with xz: `python3 tools/deb_xz.py FILE.deb...` (desktop.yml, after `cargo tauri build`, before the signature).
Tauri packs `data.tar` with gzip, whose 32 kB window cannot see that `mzlab` and `mzlab-cli` hold the same engine; a window as large as the two
programs together can (49 -> 33 MB with the 64 MB of `xz -9`, 1.1 MB less with 128).
The tar inside keeps every byte: the same files, modes, owners and dates. dpkg reads `data.tar.xz` on every supported Debian and Ubuntu. Stdlib only."""
import gzip
import lzma
import sys
from pathlib import Path

MAGIC = b"!<arch>\n"
HEAD = 60     # the header of an `ar` member: name 16, date 12, owner 6, group 6, mode 8, size 10, end mark 2

XZ = [{"id": lzma.FILTER_LZMA2, "preset": 9 | lzma.PRESET_EXTREME, "dict_size": 128 << 20}]


def members(deb: bytes) -> list[tuple[bytes, bytes]]:
    """(header, content) of each member, in order."""
    if not deb.startswith(MAGIC):
        raise ValueError("not a .deb package")
    out, at = [], len(MAGIC)
    while at < len(deb):
        head = deb[at:at + HEAD]
        if len(head) < HEAD or head[58:] != b"`\n":
            raise ValueError("damaged .deb package")
        size = int(head[48:58])
        body = deb[at + HEAD:at + HEAD + size]
        if len(body) != size:
            raise ValueError("truncated .deb package")
        out.append((head, body))
        at += HEAD + size + size % 2
    return out


def repack(deb: bytes) -> bytes:
    """The same package with `data.tar.xz` in place of `data.tar.gz`; unchanged when it has no gzip member."""
    out = [MAGIC]
    for head, body in members(deb):
        if head[:16].rstrip(b" /") == b"data.tar.gz":
            body = lzma.compress(gzip.decompress(body), filters=XZ)
            head = b"data.tar.xz".ljust(16) + head[16:48] + str(len(body)).encode().ljust(10) + head[58:]
        out += [head, body, b"\n" * (len(body) % 2)]
    return b"".join(out)


def main(paths: list[str]) -> int:
    if not paths:
        print("usage: deb_xz.py FILE.deb...", file=sys.stderr)
        return 2
    for p in map(Path, paths):
        old = p.read_bytes()
        new = repack(old)
        p.write_bytes(new)
        print(f"{p.name}: {len(old)} -> {len(new)} B")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
